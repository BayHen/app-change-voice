pub mod ai;
mod application;
pub mod audio;
pub mod backup;
pub mod diagnostics;
pub mod effects;
pub mod hotkeys;
pub mod platform;
pub mod plugins;
pub mod presets;
pub mod profiles;
pub mod routing;
pub mod soundboard;
pub mod tray;

use ai::{AIModelManager, AIModelStatus, AIProviderStatus};
use audio::{AudioEngine, NullAudioEngine};
use audio::{
    config::{self, AudioDevicePreferences, StoredDeviceSelection},
    devices::{
        AudioDeviceInfo, AudioDeviceProvider, AudioDeviceSnapshot, DeviceKind, resolve_selection,
    },
    errors::AudioDeviceError,
    noise::{self, NoiseSettings},
    recording::{RecordingSource, RecordingStatus},
    stream::{AudioRuntimeStatus, AudioStreamManager},
};
use backup::{
    BackupManifest, BackupPreview, LocalOnlySyncProvider, PortableSoundboardEntry, RestoreMode,
    SyncProvider, SyncStatus,
};
use diagnostics::AudioDiagnosticsReport;
use effects::{
    gain::{self, VolumeSettings},
    parameters::EffectParameters,
};
use hotkeys::{
    config::HotkeyConfiguration,
    manager::{HotkeyManager, HotkeyState},
};
use platform::PlatformInfo;
use plugins::{EffectDescriptor, EffectRegistry, PluginStatus};
use presets::{
    PresetRegistry, VoicePreset, repository::JsonPresetRepository, service::UserPresetService,
    validation::validate_preset,
};
use profiles::{ApplicationProfile, ProfileRepository};
use routing::{
    AudioRoutingService, RoutingConfiguration, RoutingStatus, errors::RoutingError,
    likely_virtual_device,
};
use serde::Serialize;
use soundboard::hotkeys::{SoundboardHotkeyState, SoundboardHotkeys};
use soundboard::{SoundEntry, repository::SoundboardRepository};
use std::{path::PathBuf, sync::Mutex};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_global_shortcut::ShortcutState;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AppStatus {
    app_name: &'static str,
    version: &'static str,
    platform: String,
    audio_engine_ready: bool,
}

const UPDATE_ENDPOINT: &str =
    "https://github.com/BayHen/app-change-voice/releases/latest/download/latest.json";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct UpdateConfiguration {
    configured: bool,
    endpoint: &'static str,
    signature_verification_required: bool,
    allow_downgrades: bool,
}

#[tauri::command]
fn get_update_configuration() -> UpdateConfiguration {
    UpdateConfiguration {
        configured: option_env!("VOICEMORPH_UPDATER_PUBLIC_KEY")
            .is_some_and(|value| !value.trim().is_empty()),
        endpoint: UPDATE_ENDPOINT,
        signature_verification_required: true,
        allow_downgrades: false,
    }
}

#[tauri::command]
fn get_app_status() -> AppStatus {
    let platform = platform::current_platform();
    let engine = NullAudioEngine;

    AppStatus {
        app_name: "VoiceMorph Studio",
        version: env!("CARGO_PKG_VERSION"),
        platform: format!("{}-{}", platform.os_name(), platform.architecture()),
        audio_engine_ready: engine.is_ready(),
    }
}

fn diagnostics_report(
    devices: &mut AudioDeviceService,
    runtime: &AudioStreamManager,
) -> Result<AudioDiagnosticsReport, String> {
    let snapshot = devices.refresh().map_err(|error| error.to_string())?;
    Ok(AudioDiagnosticsReport::new(
        &snapshot,
        runtime.status(),
        runtime.routing_status(),
    ))
}

#[tauri::command]
fn get_audio_diagnostics(
    devices: State<'_, AudioDeviceState>,
    runtime: State<'_, AudioRuntimeState>,
) -> Result<AudioDiagnosticsReport, String> {
    let mut devices = devices.lock().map_err(|_| "Device lock was poisoned")?;
    let runtime = runtime.lock().map_err(|_| "Runtime lock was poisoned")?;
    diagnostics_report(&mut devices, &runtime)
}

#[tauri::command]
fn export_audio_diagnostics(
    path: PathBuf,
    devices: State<'_, AudioDeviceState>,
    runtime: State<'_, AudioRuntimeState>,
) -> Result<(), String> {
    let mut devices = devices.lock().map_err(|_| "Device lock was poisoned")?;
    let runtime = runtime.lock().map_err(|_| "Runtime lock was poisoned")?;
    diagnostics::write_atomic(&path, &diagnostics_report(&mut devices, &runtime)?)
}

struct AudioDeviceService {
    provider: Box<dyn AudioDeviceProvider>,
    preferences_path: PathBuf,
    preferences: AudioDevicePreferences,
}

impl AudioDeviceService {
    fn new(
        provider: impl AudioDeviceProvider + 'static,
        preferences_path: PathBuf,
    ) -> Result<Self, AudioDeviceError> {
        let preferences = config::load(&preferences_path)?;
        Ok(Self {
            provider: Box::new(provider),
            preferences_path,
            preferences,
        })
    }

    fn refresh(&mut self) -> Result<AudioDeviceSnapshot, AudioDeviceError> {
        let (input_devices, output_devices) = self.provider.enumerate()?;
        let input_selection = resolve_selection(&input_devices, self.preferences.input.as_ref());
        let output_selection = resolve_selection(&output_devices, self.preferences.output.as_ref());
        let mut preferences_changed = false;
        for (kind, selection, devices) in [
            (DeviceKind::Input, &input_selection, &input_devices),
            (DeviceKind::Output, &output_selection, &output_devices),
        ] {
            if selection.message.is_some()
                && let Some(device) = selection
                    .selected_id
                    .as_ref()
                    .and_then(|id| devices.iter().find(|device| &device.id == id))
            {
                self.preferences.set_selection(
                    kind,
                    StoredDeviceSelection {
                        id: device.id.clone(),
                        fingerprint: device.fingerprint.clone(),
                    },
                );
                preferences_changed = true;
            }
        }
        if preferences_changed {
            config::save(&self.preferences_path, &self.preferences)?;
        }
        Ok(AudioDeviceSnapshot {
            input_devices,
            output_devices,
            input_selection,
            output_selection,
        })
    }

    fn select(
        &mut self,
        kind: DeviceKind,
        id: &str,
    ) -> Result<AudioDeviceSnapshot, AudioDeviceError> {
        let snapshot = self.refresh()?;
        let devices = match kind {
            DeviceKind::Input => &snapshot.input_devices,
            DeviceKind::Output => &snapshot.output_devices,
        };
        let device = devices
            .iter()
            .find(|device| device.id == id)
            .ok_or_else(|| AudioDeviceError::device_not_found(id))?;
        self.preferences.set_selection(
            kind,
            StoredDeviceSelection {
                id: device.id.clone(),
                fingerprint: device.fingerprint.clone(),
            },
        );
        config::save(&self.preferences_path, &self.preferences)?;
        self.refresh()
    }
}

type AudioDeviceState = Mutex<AudioDeviceService>;
type AudioRuntimeState = Mutex<AudioStreamManager>;
type UserPresetState = Mutex<UserPresetService>;
type PluginState = Mutex<EffectRegistry>;
type ProfileState = Mutex<ProfileRepository>;
type SoundboardState = Mutex<SoundboardRepository>;
type AIModelState = Mutex<AIModelManager>;
type AgentVoiceState = Mutex<ai::agents::AgentLibrary>;
type VoicePackState = ai::packs::PackManager;
struct VolumeConfigPath(PathBuf);
struct NoiseConfigPath(PathBuf);
struct RoutingConfigPath(PathBuf);
struct HotkeyConfigPath(PathBuf);
struct BackupSafetyPath(PathBuf);

#[tauri::command]
fn get_ai_models(
    state: State<'_, AIModelState>,
    runtime: State<'_, AudioRuntimeState>,
) -> Result<Vec<AIModelStatus>, String> {
    let engine = runtime
        .lock()
        .map_err(|_| "Audio runtime lock was poisoned")?
        .ai
        .status();
    let mut models = state
        .lock()
        .map_err(|_| "AI model lock was poisoned")?
        .list();
    for model in &mut models {
        if model.metadata.backend == "w-okada-rvc" {
            model.runtime_available = engine.runtime_installed;
            model.enabled = engine.model_id.as_deref() == Some(&model.metadata.id)
                && matches!(engine.state.as_str(), "ready" | "converting");
            model.status_message = if !model.integrity_verified {
                "Model integrity check failed"
            } else if engine.runtime_installed {
                "RVC ONNX stored; compatibility is checked when loading"
            } else {
                "Install a managed w-okada runtime to load this RVC model"
            }
            .into();
        }
    }
    Ok(models)
}

#[tauri::command]
fn get_ai_provider_status(state: State<'_, AudioRuntimeState>) -> Result<AIProviderStatus, String> {
    let engine = state
        .lock()
        .map_err(|_| "Audio runtime lock was poisoned")?
        .ai
        .status();
    let running = matches!(engine.state.as_str(), "ready" | "converting");
    Ok(AIProviderStatus {
        offline_only: true,
        inference_backend: if engine.mode == "wOkada" { "Managed w-okada RVC" } else { "Classic Rust DSP" }.into(),
        gpu_verified: running && engine.provider.as_deref() == Some("cuda"),
        active_model_id: if running { engine.model_id } else { None },
        fallback_active: engine.mode == "classicDsp" || engine.classic_fallback_active,
        message: engine.message.unwrap_or_else(|| {
            if running { "AI model loaded; conversion telemetry is available in AI Voice Studio" }
            else { "AI is not converting. Classic voice is used only when explicitly selected or opted into." }.into()
        }),
    })
}

#[tauri::command]
fn get_voice_pack_status(state: State<'_, VoicePackState>) -> ai::packs::PackStatus {
    state.snapshot()
}
#[tauri::command]
fn cancel_voice_pack(state: State<'_, VoicePackState>) -> Result<(), String> {
    state.request_cancel()
}

#[tauri::command]
async fn inspect_hf_voice(url: String) -> Result<ai::packs::RemoteArtifact, String> {
    tauri::async_runtime::spawn_blocking(move || ai::packs::inspect_hf(&url))
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn install_voice_pack(
    app: AppHandle,
    request: ai::packs::InstallRequest,
) -> Result<ai::packs::PackStatus, String> {
    let manager = app.state::<VoicePackState>().inner().clone();
    let (root, config) = {
        let state = app.state::<AudioRuntimeState>();
        let audio = state.lock().map_err(|_| "Audio lock")?;
        if audio
            .ai
            .installing
            .load(std::sync::atomic::Ordering::Acquire)
        {
            return Err("Wait for the runtime operation before installing a voice pack".into());
        }
        if matches!(
            audio.ai.status().state.as_str(),
            "starting" | "ready" | "converting"
        ) {
            return Err("Stop live AI before installing or validating a voice pack".into());
        }
        manager.begin(&request)?;
        (audio.ai.runtime_root(), audio.ai.status().config)
    };
    let snapshot = manager.snapshot();
    tauri::async_runtime::spawn_blocking(move || {
        let models = app.state::<AIModelState>();
        let agents = app.state::<AgentVoiceState>();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            manager.install(request, &root, &config, &models, &agents)
        }))
        .unwrap_or_else(|_| {
            Err("Voice pack worker stopped unexpectedly. Restart VoiceMorph and retry.".into())
        });
        manager.finish(result);
    });
    Ok(snapshot)
}
#[tauri::command]
fn reset_agent_recommendations(
    app: AppHandle,
    agent_id: String,
) -> Result<ai::engine::EngineStatus, String> {
    let sha = {
        let models = app.state::<AIModelState>();
        let models = models.lock().map_err(|_| "Model lock")?;
        let agents = app.state::<AgentVoiceState>();
        let agents = agents.lock().map_err(|_| "Agent lock")?;
        agents.resolve(&agent_id, &models)?.0.sha256
    };
    let audio = app.state::<AudioRuntimeState>();
    let mut audio = audio.lock().map_err(|_| "Audio lock")?;
    let runtime_root = audio.ai.runtime_root();
    let manifest = ai::runtime::installed_manifest(&runtime_root)?;
    let _ = manifest;
    let digest: String = serde_json::from_slice(
        &std::fs::read(runtime_root.join("current.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let receipt = app
        .state::<VoicePackState>()
        .receipt(&sha, &digest)
        .ok_or("Run Voice Pack validation before resetting to measured settings")?;
    audio.ai.save_config(receipt.config)?;
    Ok(audio.ai.status())
}

#[tauri::command]
async fn get_agent_voices(app: AppHandle) -> Result<Vec<ai::agents::AgentVoice>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let models = app.state::<AIModelState>();
        let models = models.lock().map_err(|_| "Model lock")?;
        let agents = app.state::<AgentVoiceState>();
        let agents = agents.lock().map_err(|_| "Agent library lock")?;
        let manager=app.state::<VoicePackState>();
        let audio=app.state::<AudioRuntimeState>();let root=audio.lock().map_err(|_|"Audio lock")?.ai.runtime_root();
        let digest=ai::runtime::installed_manifest(&root).ok().and_then(|_|std::fs::read(root.join("current.json")).ok()).and_then(|b|serde_json::from_slice::<String>(&b).ok());
        let mut voices=agents.list(&models);
        for voice in &mut voices {if let Some(binding)=&voice.binding&& digest.as_deref().is_some_and(|d|manager.receipt(&binding.sha256,d).is_some())&&voice.state!="error"{voice.state="ready".into();voice.message="Actual neural inference validated for this runtime; perceptual listening still required.".into();}}
        Ok(voices)
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn assign_agent_voice(
    app: AppHandle,
    agent_id: String,
    binding: ai::agents::Binding,
) -> Result<(), String> {
    if ai::agents::original_name(&agent_id).is_some() {
        return Err("Original profiles require a verified voice pack manifest".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let models = app.state::<AIModelState>();
        let models = models.lock().map_err(|_| "Model lock")?;
        let agents = app.state::<AgentVoiceState>();
        let mut agents = agents.lock().map_err(|_| "Agent library lock")?;
        agents.assign(&agent_id, binding, &models)
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
fn remove_agent_voice(
    agent_id: String,
    state: State<'_, AgentVoiceState>,
    packs: State<'_, VoicePackState>,
) -> Result<(), String> {
    if packs.busy.load(std::sync::atomic::Ordering::Acquire) {
        return Err(
            "Wait for the pack installation to finish before removing an assignment".into(),
        );
    }
    state
        .lock()
        .map_err(|_| "Agent library lock")?
        .remove(&agent_id)?;
    if ai::agents::original_name(&agent_id).is_some() {
        let path = packs
            .root
            .join("original-provenance")
            .join(format!("{agent_id}.json"));
        match std::fs::remove_file(path) {
            Ok(()) => (),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(())
}
#[tauri::command]
async fn compare_agent_voice(
    app: AppHandle,
    agent_id: String,
    source_path: PathBuf,
    consent_confirmed: bool,
) -> Result<ai::comparison::Comparison, String> {
    if !consent_confirmed {
        return Err("Confirm permission to process the selected WAV locally".into());
    }
    let (root, base, effects) = {
        let state = app.state::<AudioRuntimeState>();
        let audio = state.lock().map_err(|_| "Audio lock")?;
        if matches!(
            audio.ai.status().state.as_str(),
            "starting" | "ready" | "converting"
        ) {
            return Err(
                "Stop live AI before file comparison to free the model session and GPU memory"
                    .into(),
            );
        }
        (
            audio.ai.runtime_root(),
            audio.ai.status().config,
            audio.effect_parameters(),
        )
    };
    tauri::async_runtime::spawn_blocking(move || {
        let (model, path, binding) = {
            let models = app.state::<AIModelState>();
            let models = models.lock().map_err(|_| "Model lock")?;
            let agents = app.state::<AgentVoiceState>();
            let agents = agents.lock().map_err(|_| "Agent lock")?;
            agents.resolve(&agent_id, &models)?
        };
        let mut config = ai::agents::quality_config(&base, &binding.quality_mode)?;
        if ai::agents::original_name(&agent_id).is_some() {
            let validated = agent_validation(&app, &agent_id, &model, &root)?;
            apply_agent_validation(&mut config, validated.config);
        }
        ai::comparison::compare(&root, &model, &path, &source_path, true, &config, effects)
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn calibrate_agent_voice(
    app: AppHandle,
    agent_id: String,
    source_path: PathBuf,
    consent_confirmed: bool,
) -> Result<ai::comparison::Analysis, String> {
    if !consent_confirmed {
        return Err("Confirm permission to analyze the selected recording locally".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let model = {
            let models = app.state::<AIModelState>();
            let models = models.lock().map_err(|_| "Model lock")?;
            let agents = app.state::<AgentVoiceState>();
            let agents = agents.lock().map_err(|_| "Agent lock")?;
            agents.resolve(&agent_id, &models)?.0
        };
        let (rate, samples) = presets::preview::read_source(&source_path, true)?;
        let report = ai::comparison::analyze(rate, &samples);
        let root = app
            .path()
            .app_data_dir()
            .map_err(|e| e.to_string())?
            .join("voice-calibration");
        std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        let path = root.join(format!("{}-{}.json", agent_id, model.sha256));
        let tmp = path.with_extension("json.new");
        std::fs::write(
            &tmp,
            serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        ai::runtime::replace_file(&tmp, &path)?;
        Ok(report)
    })
    .await
    .map_err(|e| e.to_string())?
}

fn agent_validation(
    app: &AppHandle,
    agent_id: &str,
    model: &ai::models::AIModelMetadata,
    root: &std::path::Path,
) -> Result<ai::packs::Receipt, String> {
    ai::runtime::installed_manifest(root)?;
    let digest: String = serde_json::from_slice(
        &std::fs::read(root.join("current.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let receipt = app
        .state::<VoicePackState>()
        .receipt(&model.sha256, &digest)
        .ok_or("Validate this model in Voice Pack Manager first")?;
    if ai::agents::original_name(agent_id).is_some()
        && (receipt.detected["originalPack"]["profileId"] != agent_id
            || receipt.detected["indexAvailable"] != true
            || receipt.detected["originalPack"]["featureIndex"]["sha256"].as_str()
                != model.feature_index_sha256.as_deref())
    {
        return Err("Revalidate the original voice pack and its feature index".into());
    }
    Ok(receipt)
}

fn apply_agent_validation(
    config: &mut ai::config::EngineConfig,
    validated: ai::config::EngineConfig,
) {
    config.f0_method = validated.f0_method;
    config.index_rate = config.index_rate.or(validated.index_rate);
    config.protect = config.protect.or(validated.protect);
}

#[tauri::command]
async fn start_agent_voice(
    app: AppHandle,
    agent_id: String,
) -> Result<ai::engine::EngineStatus, String> {
    let (model_id, quality_mode, validated_config) = {
        let models = app.state::<AIModelState>();
        let models = models.lock().map_err(|_| "Model lock")?;
        let agents = app.state::<AgentVoiceState>();
        let agents = agents.lock().map_err(|_| "Agent library lock")?;
        let (model, _, binding) = agents.resolve(&agent_id, &models)?;
        let audio = app.state::<AudioRuntimeState>();
        let root = audio.lock().map_err(|_| "Audio lock")?.ai.runtime_root();
        let receipt = agent_validation(&app, &agent_id, &model, &root)?;
        let original = ai::agents::original_name(&agent_id).is_some();
        (
            model.id,
            binding.quality_mode,
            original.then_some(receipt.config),
        )
    };
    {
        let audio = app.state::<AudioRuntimeState>();
        let mut audio = audio.lock().map_err(|_| "Audio lock")?;
        let mut config = ai::agents::quality_config(&audio.ai.status().config, &quality_mode)?;
        if let Some(validated) = validated_config {
            apply_agent_validation(&mut config, validated);
        }
        audio.ai.save_config(config)?;
    }
    start_ai_conversion(app, model_id).await
}

#[tauri::command]
async fn inspect_voice_model(model_path: PathBuf) -> Result<ai::onnx::Inspection, String> {
    tauri::async_runtime::spawn_blocking(move || ai::onnx::inspect(&model_path))
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn register_raw_voice_model(
    app: AppHandle,
    model_path: PathBuf,
    request: ai::import::ImportRequest,
) -> Result<AIModelStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AIModelState>();
        let mut manager = state.lock().map_err(|_| "Model lock")?;
        ai::import::register(&mut manager, &model_path, request)
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn add_ai_model(
    app: AppHandle,
    manifest_path: PathBuf,
    model_path: PathBuf,
    rights_confirmed: Option<bool>,
) -> Result<AIModelStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AIModelState>();
        let mut manager = state.lock().map_err(|_| "AI model lock")?;
        manager.add_with_consent(
            &manifest_path,
            &model_path,
            rights_confirmed.unwrap_or(false),
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn get_ai_engine_status(
    state: State<'_, AudioRuntimeState>,
) -> Result<ai::engine::EngineStatus, String> {
    Ok(state
        .lock()
        .map_err(|_| "Audio runtime lock was poisoned")?
        .ai
        .status())
}

#[tauri::command]
async fn detect_ai_hardware(app: AppHandle) -> Result<ai::engine::EngineStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        use std::sync::atomic::Ordering;
        let state = app.state::<AudioRuntimeState>();
        let (root, busy, cancel) = {
            let audio = state
                .lock()
                .map_err(|_| "Audio runtime lock was poisoned")?;
            if matches!(
                audio.ai.status().state.as_str(),
                "starting" | "ready" | "converting"
            ) {
                return Err("Stop AI before checking hardware".to_string());
            }
            audio
                .ai
                .installing
                .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                .map_err(|_| "Another runtime operation is in progress")?;
            audio.ai.install_cancel.store(false, Ordering::Release);
            (
                audio.ai.runtime_root(),
                audio.ai.installing.clone(),
                audio.ai.install_cancel.clone(),
            )
        };
        let result = (|| {
            let runtime = ai::runtime::discover(&root)?;
            let mut process = ai::process::ManagedProcess::spawn(
                &runtime,
                &root.join("logs/hardware-probe.log"),
                cancel,
            )?;
            let hardware = process.call(
                serde_json::json!({"op":"hello"}),
                std::time::Duration::from_secs(90),
            )?;
            if hardware["upstreamCommit"] != ai::config::UPSTREAM_COMMIT {
                return Err("Runtime hardware probe version mismatch".to_string());
            }
            let audio = state
                .lock()
                .map_err(|_| "Audio runtime lock was poisoned")?;
            audio.ai.update(|s| s.hardware = Some(hardware));
            Ok(audio.ai.status())
        })();
        busy.store(false, Ordering::Release);
        result
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn set_ai_engine_config(
    app: AppHandle,
    config: ai::config::EngineConfig,
) -> Result<ai::engine::EngineStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AudioRuntimeState>();
        let mut audio = state
            .lock()
            .map_err(|_| "Audio runtime lock was poisoned")?;
        audio.ai.save_config(config)?;
        Ok(audio.ai.status())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn start_ai_conversion(
    app: AppHandle,
    model_id: String,
) -> Result<ai::engine::EngineStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AudioRuntimeState>();
        let (root, generation) = {
            let mut audio = state
                .lock()
                .map_err(|_| "Audio runtime lock was poisoned")?;
            if app
                .state::<VoicePackState>()
                .busy
                .load(std::sync::atomic::Ordering::Acquire)
            {
                return Err(
                    "Wait for Voice Pack validation, or cancel it before starting AI".into(),
                );
            }
            if audio
                .ai
                .installing
                .load(std::sync::atomic::Ordering::Acquire)
            {
                return Err("Runtime installation is in progress".into());
            }
            let generation = audio.ai.begin_request(&model_id);
            (audio.ai.runtime_root(), generation)
        };
        // Hashing/runtime discovery is outside the audio-control mutex and callback.
        let prepared = (|| {
            let runtime = ai::runtime::discover(&root)?;
            let models = app.state::<AIModelState>();
            let (metadata, path) = models
                .lock()
                .map_err(|_| "AI model lock was poisoned")?
                .resolve(&model_id)?;
            Ok::<_, String>((runtime, metadata, path))
        })();
        let mut audio = state
            .lock()
            .map_err(|_| "Audio runtime lock was poisoned")?;
        if audio
            .ai
            .shared
            .generation
            .load(std::sync::atomic::Ordering::Acquire)
            != generation
        {
            return Err("AI start was cancelled or superseded".into());
        }
        match prepared {
            Ok((runtime, metadata, path)) => {
                let result = audio.ai.start(runtime, metadata, path);
                if let Err(e) = &result {
                    audio.ai.reject_request(e.clone());
                }
                result
            }
            Err(e) => {
                audio.ai.reject_request(e.clone());
                Err(e)
            }
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn stop_ai_conversion(app: AppHandle) -> Result<ai::engine::EngineStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AudioRuntimeState>();
        let mut audio = state
            .lock()
            .map_err(|_| "Audio runtime lock was poisoned")?;
        audio.ai.stop();
        Ok(audio.ai.status())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn select_classic_voice(app: AppHandle) -> Result<ai::engine::EngineStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AudioRuntimeState>();
        let mut audio = state
            .lock()
            .map_err(|_| "Audio runtime lock was poisoned")?;
        audio.ai.select_classic();
        Ok(audio.ai.status())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn install_recommended_ai_runtime(
    app: AppHandle,
) -> Result<ai::engine::EngineStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        use std::sync::atomic::Ordering;
        if !cfg!(all(windows, target_arch = "x86_64")) { return Err("Recommended runtime supports Windows x64".to_string()); }
        let state = app.state::<AudioRuntimeState>();
        let (root, cancel, busy, snapshot) = {
            let audio = state.lock().map_err(|_| "Audio runtime lock was poisoned")?;
            if app.state::<VoicePackState>().busy.load(std::sync::atomic::Ordering::Acquire) {
                return Err("Wait for the voice pack job, or cancel it before changing the runtime".into());
            }
            if matches!(audio.ai.status().state.as_str(), "starting" | "ready" | "converting") {
                return Err("Stop AI before installing/updating its runtime".to_string());
            }
            audio.ai.installing.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                .map_err(|_| "Another runtime operation is in progress")?;
            audio.ai.install_cancel.store(false, Ordering::Release);
            audio.ai.update(|s| { s.install.installing = true; s.install.message = None; s.hardware = None; s.download = None; });
            (audio.ai.runtime_root(), audio.ai.install_cancel.clone(), audio.ai.installing.clone(), audio.ai.snapshot.clone())
        };
        let result = ai::bootstrap::install(&root, &cancel, |progress| {
            if let Ok(mut status) = snapshot.lock() { status.download = Some(progress); }
        });
        busy.store(false, Ordering::Release);
        let audio = state.lock().map_err(|_| "Audio runtime lock was poisoned")?;
        audio.ai.update(|s| {
            s.install.installing = false;
            match &result {
                Ok(runtime) => { s.runtime_installed = true; s.install.installed = true; s.state = "stopped".into();
                    s.runtime_version = Some(runtime.manifest.version.clone()); s.install.version = s.runtime_version.clone();
                    if let Some(progress) = &mut s.download { progress.phase = "complete".into(); }
                    s.install.message = Some("Recommended runtime installed. Detect hardware, then choose a licensed voice.".into()); }
                Err(error) => { s.install.message = Some(error.clone()); if let Some(progress) = &mut s.download { progress.phase = "interrupted".into(); } }
            }
        });
        result?;
        Ok(audio.ai.status())
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn install_official_ai_voice(
    app: AppHandle,
    rights_confirmed: bool,
) -> Result<ai::engine::EngineStatus, String> {
    if !rights_confirmed {
        return Err(
            "Read and acknowledge the original owner's voice/model terms before downloading".into(),
        );
    }
    tauri::async_runtime::spawn_blocking(move || {
        use std::sync::atomic::Ordering;
        let models = app.state::<AIModelState>();
        if models.lock().map_err(|_| "AI model lock was poisoned")?.resolve(ai::catalog::VOICE_ID).is_ok() {
            return Err("This official voice is already installed".to_string());
        }
        let state = app.state::<AudioRuntimeState>();
        let (root, cancel, busy, snapshot) = {
            let audio = state.lock().map_err(|_| "Audio runtime lock was poisoned")?;
            if app.state::<VoicePackState>().busy.load(std::sync::atomic::Ordering::Acquire) {
                return Err("Wait for the voice pack job, or cancel it before changing the runtime".into());
            }
            if matches!(audio.ai.status().state.as_str(), "starting" | "ready" | "converting") { return Err("Stop AI before preparing a voice model".to_string()); }
            audio.ai.installing.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).map_err(|_| "Another runtime operation is in progress")?;
            audio.ai.install_cancel.store(false, Ordering::Release);
            audio.ai.update(|s| { s.install.installing = true; s.install.message = None; s.download = None; });
            (audio.ai.runtime_root(), audio.ai.install_cancel.clone(), audio.ai.installing.clone(), audio.ai.snapshot.clone())
        };
        let result = (|| {
            let runtime = ai::runtime::discover(&root)?;
            let prepared = ai::catalog::prepare(&root, &runtime, cancel, |progress| {
                if let Ok(mut status) = snapshot.lock() { status.download = Some(progress); }
            })?;
            let result = ai::catalog::import_prepared(&mut *models.lock().map_err(|_| "AI model lock was poisoned")?, &prepared);
            if prepared.canonicalize().ok().is_some_and(|p| root.canonicalize().ok().is_some_and(|r| p.starts_with(r))) { let _ = std::fs::remove_dir_all(prepared); }
            result
        })();
        busy.store(false, Ordering::Release);
        let audio = state.lock().map_err(|_| "Audio runtime lock was poisoned")?;
        audio.ai.update(|s| {
            s.install.installing = false;
            s.install.message = Some(match &result { Ok(_) => "Official voice installed with owner attribution and terms. Select it and start AI.".into(), Err(e) => e.clone() });
            if let Some(p) = &mut s.download { p.phase = if result.is_ok() { "complete" } else { "interrupted" }.into(); }
        });
        result?;
        Ok(audio.ai.status())
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn install_ai_runtime(
    app: AppHandle,
    source: PathBuf,
    expected_sha256: String,
    publisher_confirmed: bool,
) -> Result<ai::engine::EngineStatus, String> {
    if !publisher_confirmed {
        return Err(
            "Confirm that you trust this runtime publisher before installing executable code"
                .into(),
        );
    }
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AudioRuntimeState>();
        let (root, cancel, installing, snapshot) = {
            let audio = state
                .lock()
                .map_err(|_| "Audio runtime lock was poisoned")?;
            if app
                .state::<VoicePackState>()
                .busy
                .load(std::sync::atomic::Ordering::Acquire)
            {
                return Err(
                    "Wait for the voice pack job, or cancel it before changing the runtime".into(),
                );
            }
            let engine = &audio.ai;
            if matches!(
                engine.status().state.as_str(),
                "starting" | "ready" | "converting"
            ) {
                return Err("Stop AI before installing a runtime".into());
            }
            engine
                .installing
                .compare_exchange(
                    false,
                    true,
                    std::sync::atomic::Ordering::AcqRel,
                    std::sync::atomic::Ordering::Acquire,
                )
                .map_err(|_| "A runtime operation is already running")?;
            engine
                .install_cancel
                .store(false, std::sync::atomic::Ordering::Release);
            engine.update(|s| {
                s.install.installing = true;
                s.install.message = None;
                s.install.copied_files = 0;
            });
            (
                engine.runtime_root(),
                engine.install_cancel.clone(),
                engine.installing.clone(),
                engine.snapshot.clone(),
            )
        };
        let result = ai::runtime::install(
            &source,
            &root,
            &expected_sha256,
            &cancel,
            |copied, total| {
                if let Ok(mut status) = snapshot.lock() {
                    status.install.copied_files = copied;
                    status.install.total_files = total;
                }
            },
        );
        installing.store(false, std::sync::atomic::Ordering::Release);
        let audio = state
            .lock()
            .map_err(|_| "Audio runtime lock was poisoned")?;
        audio.ai.update(|s| {
            s.install.installing = false;
            match &result {
                Ok(runtime) => {
                    s.hardware = None;
                    s.runtime_version = Some(runtime.manifest.version.clone());
                    s.install.installed = true;
                    s.install.version = Some(runtime.manifest.version.clone());
                    s.runtime_installed = true;
                    s.state = "stopped".into();
                    s.install.message = Some("Runtime installed and verified".into());
                }
                Err(e) => s.install.message = Some(e.clone()),
            }
        });
        result?;
        Ok(audio.ai.status())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn cancel_ai_runtime_install(state: State<'_, AudioRuntimeState>) -> Result<(), String> {
    state
        .lock()
        .map_err(|_| "Audio runtime lock was poisoned")?
        .ai
        .install_cancel
        .store(true, std::sync::atomic::Ordering::Release);
    Ok(())
}

#[tauri::command]
async fn uninstall_ai_runtime(app: AppHandle) -> Result<ai::engine::EngineStatus, String> {
    use std::sync::atomic::Ordering;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AudioRuntimeState>();
        let (root, busy) = {
            let audio = state
                .lock()
                .map_err(|_| "Audio runtime lock was poisoned")?;
            if app.state::<VoicePackState>().busy.load(Ordering::Acquire)
                || matches!(
                    audio.ai.status().state.as_str(),
                    "starting" | "ready" | "converting"
                )
            {
                return Err(
                    "Stop AI and finish voice pack operations before removing the runtime".into(),
                );
            }
            audio
                .ai
                .installing
                .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                .map_err(|_| "Another runtime operation is in progress")?;
            (audio.ai.runtime_root(), audio.ai.installing.clone())
        };
        let result = ai::runtime::uninstall(&root);
        let audio = state.lock().map_err(|_| "Audio runtime lock was poisoned");
        busy.store(false, Ordering::Release);
        let mut audio = audio?;
        if result.is_ok() || ai::runtime::installed_manifest(&root).is_err() {
            audio.ai.select_classic();
            audio.ai.update(|s| {
                s.runtime_installed = false;
                s.runtime_version = None;
                s.hardware = None;
                s.download = None;
                s.state = "notInstalled".into();
                s.install = Default::default();
            });
        }
        result?;
        Ok(audio.ai.status())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn rollback_ai_runtime(app: AppHandle) -> Result<ai::engine::EngineStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AudioRuntimeState>();
        let (root, busy) = {
            let audio = state
                .lock()
                .map_err(|_| "Audio runtime lock was poisoned")?;
            if app
                .state::<VoicePackState>()
                .busy
                .load(std::sync::atomic::Ordering::Acquire)
            {
                return Err(
                    "Wait for the voice pack job, or cancel it before changing the runtime".into(),
                );
            }
            if matches!(
                audio.ai.status().state.as_str(),
                "starting" | "ready" | "converting"
            ) {
                return Err("Stop AI before rolling back its runtime".into());
            }
            audio
                .ai
                .installing
                .compare_exchange(
                    false,
                    true,
                    std::sync::atomic::Ordering::AcqRel,
                    std::sync::atomic::Ordering::Acquire,
                )
                .map_err(|_| "Runtime operation in progress")?;
            (audio.ai.runtime_root(), audio.ai.installing.clone())
        };
        let result = ai::runtime::rollback(&root);
        busy.store(false, std::sync::atomic::Ordering::Release);
        result?;
        let manifest = ai::runtime::installed_manifest(&root)?;
        state
            .lock()
            .map_err(|_| "Audio runtime lock was poisoned")?
            .ai
            .update(|s| {
                s.runtime_version = Some(manifest.version.clone());
                s.install.version = Some(manifest.version);
                s.runtime_installed = true;
                s.install.installed = true;
                s.hardware = None;
                s.download = None;
                s.install.message = Some("Previous runtime restored and verified".into());
            });
        Ok(state
            .lock()
            .map_err(|_| "Audio runtime lock was poisoned")?
            .ai
            .status())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn remove_ai_model(
    id: String,
    state: State<'_, AIModelState>,
    runtime: State<'_, AudioRuntimeState>,
) -> Result<(), String> {
    let engine = runtime
        .lock()
        .map_err(|_| "Audio runtime lock was poisoned")?
        .ai
        .status();
    if engine.model_id.as_deref() == Some(&id)
        && matches!(engine.state.as_str(), "starting" | "ready" | "converting")
    {
        return Err("Stop AI before deleting its selected model".into());
    }
    state
        .lock()
        .map_err(|_| "AI model lock was poisoned")?
        .remove(&id)
}

#[tauri::command]
fn set_ai_model_enabled(
    id: String,
    enabled: bool,
    state: State<'_, AIModelState>,
) -> Result<AIProviderStatus, String> {
    state
        .lock()
        .map_err(|_| "AI model lock was poisoned")?
        .set_enabled(&id, enabled)
}

fn backup_timestamp() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|v| v.as_secs().to_string())
        .unwrap_or_else(|_| "0".into())
}
fn make_backup(
    users: &UserPresetService,
    hotkeys: &HotkeyManager,
    runtime: &AudioStreamManager,
    profiles: &ProfileRepository,
    sounds: &SoundboardRepository,
) -> BackupManifest {
    BackupManifest {
        backup_schema_version: backup::BACKUP_SCHEMA_VERSION,
        application_version: env!("CARGO_PKG_VERSION").into(),
        created_at: backup_timestamp(),
        presets: users.all().to_vec(),
        hotkeys: hotkeys.configuration().clone(),
        volume_settings: runtime.volume_settings(),
        noise_settings: runtime.noise_settings(),
        application_profiles: profiles.all(),
        soundboard_metadata: sounds
            .list()
            .into_iter()
            .map(|s| PortableSoundboardEntry {
                id: s.id,
                name: s.name,
                category: s.category,
                favorite: s.favorite,
                volume_percent: s.volume_percent,
                route: s.route,
                hotkey: s.hotkey,
            })
            .collect(),
    }
}

#[tauri::command]
fn export_all_settings(
    path: PathBuf,
    users: State<'_, UserPresetState>,
    hotkeys: State<'_, HotkeyState>,
    runtime: State<'_, AudioRuntimeState>,
    profiles: State<'_, ProfileState>,
    sounds: State<'_, SoundboardState>,
) -> Result<(), String> {
    let users = users.lock().map_err(|_| "Preset lock was poisoned")?;
    let hotkeys = hotkeys.lock().map_err(|_| "Hotkey lock was poisoned")?;
    let runtime = runtime.lock().map_err(|_| "Runtime lock was poisoned")?;
    let profiles = profiles.lock().map_err(|_| "Profile lock was poisoned")?;
    let sounds = sounds.lock().map_err(|_| "Soundboard lock was poisoned")?;
    backup::write(
        &path,
        &make_backup(&users, &hotkeys, &runtime, &profiles, &sounds),
    )
}
#[tauri::command]
fn export_all_presets(path: PathBuf, users: State<'_, UserPresetState>) -> Result<(), String> {
    backup::write_presets(
        &path,
        users.lock().map_err(|_| "Preset lock was poisoned")?.all(),
    )
}
#[tauri::command]
fn import_all_presets(
    path: PathBuf,
    mode: RestoreMode,
    users: State<'_, UserPresetState>,
) -> Result<usize, String> {
    let incoming = backup::read_presets(&path)?;
    let mut users = users.lock().map_err(|_| "Preset lock was poisoned")?;
    let mut next = if matches!(mode, RestoreMode::Merge) {
        users.all().to_vec()
    } else {
        vec![]
    };
    for preset in incoming {
        if let Some(index) = next.iter().position(|p| p.id == preset.id) {
            next[index] = preset
        } else {
            next.push(preset)
        }
    }
    let count = next.len();
    users.replace_all(next)?;
    Ok(count)
}
#[tauri::command]
fn preview_backup(
    path: PathBuf,
    users: State<'_, UserPresetState>,
    profiles: State<'_, ProfileState>,
) -> Result<BackupPreview, String> {
    let value = backup::read(&path)?;
    let preset_ids: std::collections::HashSet<String> = users
        .lock()
        .map_err(|_| "Preset lock was poisoned")?
        .all()
        .iter()
        .map(|p| p.id.clone())
        .collect();
    let profile_ids: std::collections::HashSet<_> = profiles
        .lock()
        .map_err(|_| "Profile lock was poisoned")?
        .all()
        .into_iter()
        .map(|p| p.id)
        .collect();
    Ok(BackupPreview {
        application_version: value.application_version,
        created_at: value.created_at,
        preset_count: value.presets.len(),
        profile_count: value.application_profiles.len(),
        sound_count: value.soundboard_metadata.len(),
        preset_conflicts: value
            .presets
            .iter()
            .filter(|p| preset_ids.contains(&p.id))
            .map(|p| p.id.clone())
            .collect(),
        profile_conflicts: value
            .application_profiles
            .iter()
            .filter(|p| profile_ids.contains(&p.id))
            .map(|p| p.id.clone())
            .collect(),
        portable: true,
        warnings: vec!["Soundboard audio files and recordings are not included.".into()],
    })
}
#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn restore_backup(
    path: PathBuf,
    mode: RestoreMode,
    app: AppHandle,
    users: State<'_, UserPresetState>,
    hotkeys: State<'_, HotkeyState>,
    runtime: State<'_, AudioRuntimeState>,
    profiles: State<'_, ProfileState>,
    sounds: State<'_, SoundboardState>,
    sound_hotkeys: State<'_, SoundboardHotkeyState>,
    volume_path: State<'_, VolumeConfigPath>,
    noise_path: State<'_, NoiseConfigPath>,
    hotkey_path: State<'_, HotkeyConfigPath>,
    safety: State<'_, BackupSafetyPath>,
) -> Result<BackupPreview, String> {
    let incoming = backup::read(&path)?;
    let mut users = users.lock().map_err(|_| "Preset lock was poisoned")?;
    let mut hotkeys = hotkeys.lock().map_err(|_| "Hotkey lock was poisoned")?;
    let mut runtime = runtime.lock().map_err(|_| "Runtime lock was poisoned")?;
    let mut profiles = profiles.lock().map_err(|_| "Profile lock was poisoned")?;
    let mut sounds = sounds.lock().map_err(|_| "Soundboard lock was poisoned")?;
    let mut sound_hotkeys = sound_hotkeys
        .lock()
        .map_err(|_| "Soundboard hotkey lock was poisoned")?;
    let current = make_backup(&users, &hotkeys, &runtime, &profiles, &sounds);
    backup::write(&safety.0, &current)?;
    let merge = matches!(mode, RestoreMode::Merge);
    let mut next_presets = if merge {
        current.presets.clone()
    } else {
        vec![]
    };
    for p in incoming.presets.clone() {
        if let Some(i) = next_presets.iter().position(|x| x.id == p.id) {
            next_presets[i] = p
        } else {
            next_presets.push(p)
        }
    }
    let mut next_profiles = if merge {
        current.application_profiles.clone()
    } else {
        vec![]
    };
    for p in incoming.application_profiles.clone() {
        if let Some(i) = next_profiles.iter().position(|x| x.id == p.id) {
            next_profiles[i] = p
        } else {
            next_profiles.push(p)
        }
    }
    let old_sounds = sounds.list();
    let mut next_sounds = if merge { old_sounds.clone() } else { vec![] };
    for meta in incoming.soundboard_metadata.clone() {
        let existing = old_sounds.iter().find(|s| s.id == meta.id);
        let entry = SoundEntry {
            id: meta.id,
            name: meta.name,
            file_path: existing.map(|s| s.file_path.clone()).unwrap_or_default(),
            category: meta.category,
            favorite: meta.favorite,
            volume_percent: meta.volume_percent,
            route: meta.route,
            hotkey: meta.hotkey,
            duration_seconds: existing.map(|s| s.duration_seconds).unwrap_or(0.0),
            missing: existing.map(|s| s.missing).unwrap_or(true),
        };
        if let Some(i) = next_sounds.iter().position(|s| s.id == entry.id) {
            next_sounds[i] = entry
        } else {
            next_sounds.push(entry)
        }
    }
    let result = (|| {
        users.replace_all(next_presets)?;
        profiles.replace_all(next_profiles)?;
        sounds.replace_all(next_sounds)?;
        hotkeys.apply(&app, incoming.hotkeys.clone())?;
        sound_hotkeys.apply(&app, &sounds.list())?;
        hotkeys::config::save(&hotkey_path.0, hotkeys.configuration())?;
        gain::save(&volume_path.0, incoming.volume_settings).map_err(|e| e.to_string())?;
        noise::save(&noise_path.0, incoming.noise_settings).map_err(|e| e.to_string())?;
        runtime.set_volume_settings(incoming.volume_settings);
        runtime.set_noise_settings(incoming.noise_settings);
        runtime.set_soundboard_entries(sounds.list());
        Ok::<(), String>(())
    })();
    if let Err(error) = result {
        let _ = users.replace_all(current.presets.clone());
        let _ = profiles.replace_all(current.application_profiles.clone());
        let _ = sounds.replace_all(old_sounds.clone());
        let _ = hotkeys.apply(&app, current.hotkeys.clone());
        let _ = sound_hotkeys.apply(&app, &old_sounds);
        let _ = hotkeys::config::save(&hotkey_path.0, &current.hotkeys);
        let _ = gain::save(&volume_path.0, current.volume_settings);
        let _ = noise::save(&noise_path.0, current.noise_settings);
        runtime.set_volume_settings(current.volume_settings);
        runtime.set_noise_settings(current.noise_settings);
        return Err(format!("Restore rolled back: {error}"));
    }
    Ok(BackupPreview {
        application_version: incoming.application_version,
        created_at: incoming.created_at,
        preset_count: incoming.presets.len(),
        profile_count: incoming.application_profiles.len(),
        sound_count: incoming.soundboard_metadata.len(),
        preset_conflicts: vec![],
        profile_conflicts: vec![],
        portable: true,
        warnings: vec![],
    })
}
#[tauri::command]
fn get_sync_status() -> SyncStatus {
    LocalOnlySyncProvider.status()
}

#[tauri::command]
fn get_application_profiles(
    state: State<'_, ProfileState>,
) -> Result<Vec<ApplicationProfile>, String> {
    Ok(state
        .lock()
        .map_err(|_| "Profile repository lock was poisoned")?
        .all())
}
#[tauri::command]
fn save_application_profile(
    profile: ApplicationProfile,
    state: State<'_, ProfileState>,
) -> Result<ApplicationProfile, String> {
    state
        .lock()
        .map_err(|_| "Profile repository lock was poisoned")?
        .save(profile)
}
#[tauri::command]
fn delete_application_profile(id: String, state: State<'_, ProfileState>) -> Result<(), String> {
    state
        .lock()
        .map_err(|_| "Profile repository lock was poisoned")?
        .delete(&id)
}
#[tauri::command]
fn apply_application_profile(
    profile_id: String,
    profiles: State<'_, ProfileState>,
    registry: State<'_, PresetRegistry>,
    users: State<'_, UserPresetState>,
    runtime: State<'_, AudioRuntimeState>,
) -> Result<ApplicationProfile, AudioDeviceError> {
    let profile = profiles
        .lock()
        .map_err(|_| AudioDeviceError::backend("Profile repository lock was poisoned"))?
        .all()
        .into_iter()
        .find(|p| p.id == profile_id)
        .ok_or_else(|| AudioDeviceError::backend("Application profile not found"))?;
    let preset = registry
        .get(&profile.preset_id)
        .ok()
        .cloned()
        .or_else(|| users.lock().ok()?.get(&profile.preset_id).ok().cloned())
        .ok_or_else(|| {
            AudioDeviceError::backend(format!("Preset not found: {}", profile.preset_id))
        })?;
    validate_preset(&preset).map_err(AudioDeviceError::backend)?;
    let mut runtime = runtime
        .lock()
        .map_err(|_| AudioDeviceError::backend("Audio runtime lock was poisoned"))?;
    let mut volume = runtime.volume_settings();
    volume.input_percent = preset.parameters.input_gain_percent.round() as u8;
    volume.output_percent = preset.parameters.output_gain_percent.round() as u8;
    runtime.set_volume_settings(volume);
    let mut noise = runtime.noise_settings();
    noise.enabled = profile.noise_suppression;
    noise.limiter_enabled = profile.limiter_enabled;
    runtime.set_noise_settings(noise);
    runtime.apply_preset(&preset.id, preset.effect_parameters());
    Ok(profile)
}

#[tauri::command]
fn get_plugins(state: State<'_, PluginState>) -> Result<Vec<PluginStatus>, String> {
    Ok(state
        .lock()
        .map_err(|_| "Plugin registry lock was poisoned")?
        .list_plugins())
}
#[tauri::command]
fn get_registered_effects(state: State<'_, PluginState>) -> Result<Vec<EffectDescriptor>, String> {
    Ok(state
        .lock()
        .map_err(|_| "Plugin registry lock was poisoned")?
        .list_effects())
}
#[tauri::command]
fn set_plugin_enabled(
    id: String,
    enabled: bool,
    state: State<'_, PluginState>,
) -> Result<PluginStatus, String> {
    state
        .lock()
        .map_err(|_| "Plugin registry lock was poisoned")?
        .set_enabled(&id, enabled)
}
#[tauri::command]
fn get_soundboard_sounds(state: State<'_, SoundboardState>) -> Result<Vec<SoundEntry>, String> {
    Ok(state
        .lock()
        .map_err(|_| "Soundboard lock was poisoned")?
        .list())
}
#[tauri::command]
fn add_sound(
    file_path: String,
    name: String,
    state: State<'_, SoundboardState>,
    runtime: State<'_, AudioRuntimeState>,
) -> Result<SoundEntry, String> {
    let mut repo = state.lock().map_err(|_| "Soundboard lock was poisoned")?;
    let entry = repo.add(file_path, name)?;
    runtime
        .lock()
        .map_err(|_| "Audio runtime lock was poisoned")?
        .set_soundboard_entries(repo.list());
    Ok(entry)
}
#[tauri::command]
fn update_sound(
    entry: SoundEntry,
    app: AppHandle,
    state: State<'_, SoundboardState>,
    runtime: State<'_, AudioRuntimeState>,
    hotkeys: State<'_, SoundboardHotkeyState>,
) -> Result<SoundEntry, String> {
    let mut repo = state.lock().map_err(|_| "Soundboard lock was poisoned")?;
    let old = repo.list();
    let mut proposed = old.clone();
    let target = proposed
        .iter_mut()
        .find(|s| s.id == entry.id)
        .ok_or("Sound not found")?;
    *target = entry.clone();
    hotkeys
        .lock()
        .map_err(|_| "Soundboard hotkey lock was poisoned")?
        .apply(&app, &proposed)?;
    match repo.update(entry) {
        Ok(result) => {
            runtime
                .lock()
                .map_err(|_| "Audio runtime lock was poisoned")?
                .set_soundboard_entries(repo.list());
            Ok(result)
        }
        Err(error) => {
            let _ = hotkeys
                .lock()
                .map_err(|_| "Soundboard hotkey lock was poisoned")?
                .apply(&app, &old);
            Err(error)
        }
    }
}
#[tauri::command]
fn remove_sound(
    id: String,
    app: AppHandle,
    state: State<'_, SoundboardState>,
    runtime: State<'_, AudioRuntimeState>,
    hotkeys: State<'_, SoundboardHotkeyState>,
) -> Result<(), String> {
    let mut repo = state.lock().map_err(|_| "Soundboard lock was poisoned")?;
    repo.remove(&id)?;
    let entries = repo.list();
    hotkeys
        .lock()
        .map_err(|_| "Soundboard hotkey lock was poisoned")?
        .apply(&app, &entries)?;
    runtime
        .lock()
        .map_err(|_| "Audio runtime lock was poisoned")?
        .set_soundboard_entries(entries);
    Ok(())
}
#[tauri::command]
fn play_sound(id: String, runtime: State<'_, AudioRuntimeState>) -> Result<(), AudioDeviceError> {
    runtime
        .lock()
        .map_err(|_| AudioDeviceError::backend("Audio runtime lock was poisoned"))?
        .play_sound(&id)
}
#[tauri::command]
fn stop_sound(
    id: Option<String>,
    runtime: State<'_, AudioRuntimeState>,
) -> Result<(), AudioDeviceError> {
    runtime
        .lock()
        .map_err(|_| AudioDeviceError::backend("Audio runtime lock was poisoned"))?
        .stop_sound(id.as_deref())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct VirtualOutputDevice {
    #[serde(flatten)]
    device: AudioDeviceInfo,
    likely_virtual: bool,
}

fn with_audio_service<T>(
    state: State<'_, AudioDeviceState>,
    operation: impl FnOnce(&mut AudioDeviceService) -> Result<T, AudioDeviceError>,
) -> Result<T, AudioDeviceError> {
    let mut service = state
        .lock()
        .map_err(|_| AudioDeviceError::backend("Audio device state lock was poisoned"))?;
    operation(&mut service)
}

#[tauri::command]
fn get_input_devices(
    state: State<'_, AudioDeviceState>,
) -> Result<Vec<AudioDeviceInfo>, AudioDeviceError> {
    with_audio_service(state, |service| Ok(service.refresh()?.input_devices))
}

#[tauri::command]
fn get_output_devices(
    state: State<'_, AudioDeviceState>,
) -> Result<Vec<AudioDeviceInfo>, AudioDeviceError> {
    with_audio_service(state, |service| Ok(service.refresh()?.output_devices))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct DefaultDevices {
    input_id: Option<String>,
    output_id: Option<String>,
}

#[tauri::command]
fn get_default_devices(
    state: State<'_, AudioDeviceState>,
) -> Result<DefaultDevices, AudioDeviceError> {
    with_audio_service(state, |service| {
        let snapshot = service.refresh()?;
        Ok(DefaultDevices {
            input_id: snapshot
                .input_devices
                .iter()
                .find(|device| device.is_default)
                .map(|device| device.id.clone()),
            output_id: snapshot
                .output_devices
                .iter()
                .find(|device| device.is_default)
                .map(|device| device.id.clone()),
        })
    })
}

#[tauri::command]
fn select_input_device(
    id: String,
    state: State<'_, AudioDeviceState>,
    runtime: State<'_, AudioRuntimeState>,
) -> Result<AudioDeviceSnapshot, AudioDeviceError> {
    runtime
        .lock()
        .map_err(|_| AudioDeviceError::backend("Audio runtime lock was poisoned"))?
        .stop();
    with_audio_service(state, |service| service.select(DeviceKind::Input, &id))
}

#[tauri::command]
fn select_output_device(
    id: String,
    state: State<'_, AudioDeviceState>,
    runtime: State<'_, AudioRuntimeState>,
) -> Result<AudioDeviceSnapshot, AudioDeviceError> {
    runtime
        .lock()
        .map_err(|_| AudioDeviceError::backend("Audio runtime lock was poisoned"))?
        .stop();
    with_audio_service(state, |service| service.select(DeviceKind::Output, &id))
}

#[tauri::command]
fn refresh_audio_devices(
    state: State<'_, AudioDeviceState>,
) -> Result<AudioDeviceSnapshot, AudioDeviceError> {
    with_audio_service(state, AudioDeviceService::refresh)
}

#[tauri::command]
fn get_virtual_output_devices(
    state: State<'_, AudioDeviceState>,
) -> Result<Vec<VirtualOutputDevice>, AudioDeviceError> {
    with_audio_service(state, |service| {
        Ok(service
            .refresh()?
            .output_devices
            .into_iter()
            .map(|device| {
                let likely_virtual = likely_virtual_device(&device.name);
                VirtualOutputDevice {
                    device,
                    likely_virtual,
                }
            })
            .collect())
    })
}

#[tauri::command]
fn get_routing_configuration(
    state: State<'_, AudioRuntimeState>,
) -> Result<RoutingConfiguration, AudioDeviceError> {
    with_audio_runtime(state, |runtime| Ok(runtime.routing_configuration().clone()))
}

#[tauri::command]
fn repair_cable_driver(app: AppHandle) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::{OsStrExt, OsStringExt};
        let root = app.path().resource_dir().map_err(|e| e.to_string())?;
        let script = root.join("installer/install-vbcable.ps1");
        let package = root.join("vbcable");
        if !script.is_file() || !package.join("VBCABLE_Driver_Pack46.zip").is_file() {
            return Err(
                "Bundled driver is unavailable. Run the VoiceMorph release installer.".into(),
            );
        }
        let wide = |s: &std::ffi::OsStr| s.encode_wide().chain(Some(0)).collect::<Vec<u16>>();
        let verb = wide(std::ffi::OsStr::new("runas"));
        let mut system_directory = vec![0u16; 32768];
        // SAFETY: The writable buffer length is passed exactly and remains allocated.
        let length = unsafe {
            windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW(
                system_directory.as_mut_ptr(),
                system_directory.len() as u32,
            )
        } as usize;
        if length == 0 || length >= system_directory.len() {
            return Err("Cannot resolve the Windows system directory.".into());
        }
        let executable = std::ffi::OsString::from_wide(&system_directory[..length]);
        let executable = wide(
            std::path::Path::new(&executable)
                .join("WindowsPowerShell/v1.0/powershell.exe")
                .as_os_str(),
        );
        let args = format!(
            "-NoProfile -ExecutionPolicy Bypass -File \"{}\" -Root \"{}\"",
            script.display(),
            package.display()
        );
        let args = wide(std::ffi::OsStr::new(&args));
        // SAFETY: All strings are NUL-terminated and remain alive throughout the call.
        let result = unsafe {
            windows_sys::Win32::UI::Shell::ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                executable.as_ptr(),
                args.as_ptr(),
                std::ptr::null(),
                1,
            )
        } as isize;
        if result <= 32 {
            return Err(format!(
                "Driver repair was cancelled or could not start (Windows code {result})."
            ));
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = app;
        Err("VB-CABLE repair requires Windows.".into())
    }
}

#[tauri::command]
fn get_cable_status(
    app: AppHandle,
    state: State<'_, AudioDeviceState>,
) -> Result<routing::cable::CableStatus, AudioDeviceError> {
    with_audio_service(state, |service| {
        let mut status = routing::cable::status(&service.refresh()?);
        if routing::cable::restart_pending() {
            status.state = "restartRequired";
            status.message = "Restart Windows to finalize VB-CABLE installation, then rescan.";
        } else if status.state == "driverMissing"
            && app
                .path()
                .resource_dir()
                .ok()
                .is_some_and(|root| root.join("vbcable/VBCABLE_Driver_Pack46.zip").is_file())
        {
            status.state = "installationRequired";
        }
        Ok(status)
    })
}

#[tauri::command]
fn select_virtual_output_device(
    id: String,
    devices: State<'_, AudioDeviceState>,
    runtime: State<'_, AudioRuntimeState>,
    path: State<'_, RoutingConfigPath>,
) -> Result<RoutingConfiguration, RoutingError> {
    let device = {
        let mut service = devices
            .lock()
            .map_err(|_| RoutingError::new("stateLock", "Audio device state lock was poisoned"))?;
        service
            .refresh()
            .map_err(|e| RoutingError::new("enumeration", e.to_string()))?
            .output_devices
            .into_iter()
            .find(|device| device.id == id)
            .ok_or_else(|| {
                RoutingError::new(
                    "deviceNotFound",
                    "Selected virtual output is no longer available",
                )
            })?
    };
    routing::validate_virtual_output(&device.name)?;
    let configuration = RoutingConfiguration {
        output_device_id: Some(device.id),
        output_device_fingerprint: Some(device.fingerprint),
    };
    routing::save_configuration(&path.0, &configuration)?;
    let mut runtime = runtime
        .lock()
        .map_err(|_| RoutingError::new("stateLock", "Audio runtime lock was poisoned"))?;
    runtime.stop();
    runtime.set_routing_configuration(configuration.clone());
    Ok(configuration)
}

#[tauri::command]
fn get_routing_status(state: State<'_, AudioRuntimeState>) -> Result<RoutingStatus, RoutingError> {
    let runtime = state
        .lock()
        .map_err(|_| RoutingError::new("stateLock", "Audio runtime lock was poisoned"))?;
    Ok(runtime.routing_status())
}

#[tauri::command]
fn start_virtual_routing(
    state: State<'_, AudioRuntimeState>,
) -> Result<RoutingStatus, RoutingError> {
    state
        .lock()
        .map_err(|_| RoutingError::new("stateLock", "Audio runtime lock was poisoned"))?
        .start_routing()
}

#[tauri::command]
fn stop_virtual_routing(
    state: State<'_, AudioRuntimeState>,
) -> Result<RoutingStatus, RoutingError> {
    state
        .lock()
        .map_err(|_| RoutingError::new("stateLock", "Audio runtime lock was poisoned"))?
        .stop_routing()
}

#[tauri::command]
fn open_windows_sound_settings() -> Result<(), RoutingError> {
    std::process::Command::new("explorer.exe")
        .arg("ms-settings:sound")
        .spawn()
        .map(|_| ())
        .map_err(|error| RoutingError::new("openSettings", error.to_string()))
}

#[tauri::command]
fn get_hotkey_configuration(state: State<'_, HotkeyState>) -> Result<HotkeyConfiguration, String> {
    Ok(state
        .lock()
        .map_err(|_| "Hotkey state lock was poisoned")?
        .configuration()
        .clone())
}

#[tauri::command]
fn set_hotkey_configuration(
    configuration: HotkeyConfiguration,
    app: tauri::AppHandle,
    state: State<'_, HotkeyState>,
    path: State<'_, HotkeyConfigPath>,
) -> Result<HotkeyConfiguration, String> {
    let mut manager = state.lock().map_err(|_| "Hotkey state lock was poisoned")?;
    let previous = manager.configuration().clone();
    manager.apply(&app, configuration.clone())?;
    if let Err(error) = hotkeys::config::save(&path.0, &configuration) {
        let _ = manager.apply(&app, previous);
        return Err(format!("Could not persist hotkeys: {error}"));
    }
    drop(manager);
    tray::manager::refresh(&app);
    Ok(configuration)
}

#[tauri::command]
fn reset_hotkey_configuration(
    app: tauri::AppHandle,
    state: State<'_, HotkeyState>,
    path: State<'_, HotkeyConfigPath>,
) -> Result<HotkeyConfiguration, String> {
    set_hotkey_configuration(HotkeyConfiguration::default(), app, state, path)
}

fn with_audio_runtime<T>(
    state: State<'_, AudioRuntimeState>,
    operation: impl FnOnce(&mut AudioStreamManager) -> Result<T, AudioDeviceError>,
) -> Result<T, AudioDeviceError> {
    let mut runtime = state
        .lock()
        .map_err(|_| AudioDeviceError::backend("Audio runtime lock was poisoned"))?;
    operation(&mut runtime)
}

#[tauri::command]
fn start_monitoring(
    input_device_id: String,
    output_device_id: String,
    state: State<'_, AudioRuntimeState>,
) -> Result<AudioRuntimeStatus, AudioDeviceError> {
    with_audio_runtime(state, |runtime| {
        runtime.start(&input_device_id, &output_device_id)
    })
}

#[tauri::command]
fn pause_monitoring(
    state: State<'_, AudioRuntimeState>,
) -> Result<AudioRuntimeStatus, AudioDeviceError> {
    with_audio_runtime(state, AudioStreamManager::pause)
}

#[tauri::command]
fn resume_monitoring(
    state: State<'_, AudioRuntimeState>,
) -> Result<AudioRuntimeStatus, AudioDeviceError> {
    with_audio_runtime(state, AudioStreamManager::resume)
}

#[tauri::command]
fn stop_monitoring(
    state: State<'_, AudioRuntimeState>,
) -> Result<AudioRuntimeStatus, AudioDeviceError> {
    with_audio_runtime(state, |runtime| Ok(runtime.stop()))
}

#[tauri::command]
fn get_recording_status(
    state: State<'_, AudioRuntimeState>,
) -> Result<RecordingStatus, AudioDeviceError> {
    with_audio_runtime(state, |runtime| Ok(runtime.recording_status()))
}
#[tauri::command]
async fn start_recording(app: AppHandle) -> Result<RecordingStatus, AudioDeviceError> {
    recording_command(app, |runtime| runtime.start_recording()).await
}
#[tauri::command]
async fn stop_recording(app: AppHandle) -> Result<RecordingStatus, AudioDeviceError> {
    recording_command(app, |runtime| runtime.stop_recording()).await
}
#[tauri::command]
async fn play_recording(
    source: RecordingSource,
    app: AppHandle,
) -> Result<RecordingStatus, AudioDeviceError> {
    recording_command(app, move |runtime| runtime.play_recording(source)).await
}
#[tauri::command]
async fn stop_playback(app: AppHandle) -> Result<RecordingStatus, AudioDeviceError> {
    recording_command(app, |runtime| runtime.stop_playback()).await
}
#[tauri::command]
fn set_hear_myself(
    enabled: bool,
    state: State<'_, AudioRuntimeState>,
) -> Result<RecordingStatus, AudioDeviceError> {
    with_audio_runtime(state, |runtime| runtime.set_hear_myself(enabled))
}
#[tauri::command]
async fn export_recording(
    source: RecordingSource,
    path: PathBuf,
    app: AppHandle,
) -> Result<RecordingStatus, AudioDeviceError> {
    recording_command(app, move |runtime| runtime.export_recording(source, path)).await
}
#[tauri::command]
async fn delete_recording(app: AppHandle) -> Result<RecordingStatus, AudioDeviceError> {
    recording_command(app, |runtime| runtime.delete_recording()).await
}

async fn recording_command(
    app: AppHandle,
    operation: impl FnOnce(&mut AudioStreamManager) -> Result<RecordingStatus, AudioDeviceError>
    + Send
    + 'static,
) -> Result<RecordingStatus, AudioDeviceError> {
    tauri::async_runtime::spawn_blocking(move || {
        with_audio_runtime(app.state::<AudioRuntimeState>(), operation)
    })
    .await
    .map_err(|error| AudioDeviceError::backend(error.to_string()))?
}

#[tauri::command]
fn get_audio_runtime_status(
    state: State<'_, AudioRuntimeState>,
) -> Result<AudioRuntimeStatus, AudioDeviceError> {
    with_audio_runtime(state, |runtime| Ok(runtime.refresh_status()))
}

#[tauri::command]
async fn render_voice_preview(
    preset_id: String,
    source_path: PathBuf,
    consent_confirmed: bool,
    parameters: Option<EffectParameters>,
    app: AppHandle,
) -> Result<presets::preview::Preview, String> {
    let preset = app.state::<PresetRegistry>().get(&preset_id)?.clone();
    tauri::async_runtime::spawn_blocking(move || {
        presets::preview::render_with_parameters(
            &preset,
            &source_path,
            consent_confirmed,
            parameters,
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn render_ai_voice_preview(
    source_path: PathBuf,
    consent_confirmed: bool,
    app: AppHandle,
) -> Result<presets::preview::Preview, String> {
    if !consent_confirmed {
        return Err("Confirm permission to use the selected WAV".into());
    }
    let (root, config) = {
        let state = app.state::<AudioRuntimeState>();
        let audio = state.lock().map_err(|_| "Audio lock")?;
        if matches!(
            audio.ai.status().state.as_str(),
            "starting" | "ready" | "converting"
        ) {
            return Err("Stop live AI before rendering a file preview".into());
        }
        (audio.ai.runtime_root(), audio.ai.status().config)
    };
    let (model, path) = app
        .state::<AIModelState>()
        .lock()
        .map_err(|_| "Model lock")?
        .resolve(ai::catalog::VOICE_ID)?;
    tauri::async_runtime::spawn_blocking(move || {
        use ai::provider::{VoiceConversionBackend, WOkadaBackend};
        let (rate, input) = presets::preview::read_source(&source_path, true)?;
        if rate != 48000 {
            return Err(
                "AI preview currently requires a 48 kHz WAV; Classic preview supports other rates"
                    .into(),
            );
        }
        let start = std::time::Instant::now();
        let runtime = ai::runtime::discover(&root)?;
        let staged = presets::preview::PreviewModel::new(&root, &path, &model)?;
        let (mut backend, _) = WOkadaBackend::load(
            &runtime,
            &staged.path,
            &model,
            &config,
            &root.join(format!("preview-{}.log", ai::process::now_ms())),
            std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        )?;
        let silence = vec![0; config.chunk_frames];
        let mut primed = false;
        for _ in 0..6 {
            if !backend.convert(&silence)?.warming_up {
                primed = true;
                break;
            }
        }
        if !primed {
            return Err("AI preview warmup did not finish".into());
        }
        let pcm: Vec<_> = input.into_iter().map(ai::transport::to_pcm16).collect();
        let mut output = Vec::new();
        for chunk in pcm.chunks(config.chunk_frames) {
            let mut block = silence.clone();
            block[..chunk.len()].copy_from_slice(chunk);
            let result = backend.convert(&block)?;
            if result.warming_up {
                return Err("Unexpected AI warmup during preview".into());
            }
            output.extend(result.samples.into_iter().map(|v| f32::from(v) / 32768.0));
        }
        for _ in 0..2 {
            output.extend(
                backend
                    .convert(&silence)?
                    .samples
                    .into_iter()
                    .map(|v| f32::from(v) / 32768.0),
            );
        }
        presets::preview::encode(48000, output, start.elapsed().as_secs_f64() * 1000.0)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn get_audio_quality(
    state: State<'_, AudioRuntimeState>,
) -> Result<audio::quality::QualitySettings, String> {
    Ok(state.lock().map_err(|_| "Audio state lock")?.quality())
}
#[tauri::command]
fn set_audio_quality(
    settings: audio::quality::QualitySettings,
    state: State<'_, AudioRuntimeState>,
) -> Result<audio::quality::QualitySettings, String> {
    state
        .lock()
        .map_err(|_| "Audio state lock")?
        .set_quality(settings)
}
#[tauri::command]
fn get_stage_capture_status(
    state: State<'_, AudioRuntimeState>,
) -> Result<audio::capture::CaptureStatus, String> {
    Ok(state
        .lock()
        .map_err(|_| "Audio state lock")?
        .capture_status())
}
#[tauri::command]
fn start_stage_capture(
    stages: Vec<audio::capture::Stage>,
    seconds: u64,
    consent_confirmed: bool,
    state: State<'_, AudioRuntimeState>,
) -> Result<audio::capture::CaptureStatus, String> {
    state
        .lock()
        .map_err(|_| "Audio state lock")?
        .start_capture(stages, seconds, consent_confirmed)
}
#[tauri::command]
fn stop_stage_capture(
    state: State<'_, AudioRuntimeState>,
) -> Result<audio::capture::CaptureStatus, String> {
    Ok(state.lock().map_err(|_| "Audio state lock")?.stop_capture())
}

#[tauri::command]
fn get_volume_settings(
    state: State<'_, AudioRuntimeState>,
) -> Result<VolumeSettings, AudioDeviceError> {
    with_audio_runtime(state, |runtime| Ok(runtime.volume_settings()))
}

#[tauri::command]
fn set_volume_settings(
    settings: VolumeSettings,
    state: State<'_, AudioRuntimeState>,
    path: State<'_, VolumeConfigPath>,
) -> Result<VolumeSettings, AudioDeviceError> {
    let settings = settings.validated();
    gain::save(&path.0, settings)?;
    with_audio_runtime(state, |runtime| Ok(runtime.set_volume_settings(settings)))
}

#[tauri::command]
fn preview_volume_settings(
    settings: VolumeSettings,
    state: State<'_, AudioRuntimeState>,
) -> Result<VolumeSettings, AudioDeviceError> {
    with_audio_runtime(state, |runtime| Ok(runtime.set_volume_settings(settings)))
}

#[tauri::command]
fn get_noise_settings(
    state: State<'_, AudioRuntimeState>,
) -> Result<NoiseSettings, AudioDeviceError> {
    with_audio_runtime(state, |runtime| Ok(runtime.noise_settings()))
}

#[tauri::command]
fn preview_noise_settings(
    settings: NoiseSettings,
    state: State<'_, AudioRuntimeState>,
) -> Result<NoiseSettings, AudioDeviceError> {
    with_audio_runtime(state, |runtime| Ok(runtime.set_noise_settings(settings)))
}

#[tauri::command]
fn set_noise_settings(
    settings: NoiseSettings,
    state: State<'_, AudioRuntimeState>,
    path: State<'_, NoiseConfigPath>,
) -> Result<NoiseSettings, AudioDeviceError> {
    let settings = settings.validated();
    noise::save(&path.0, settings)?;
    with_audio_runtime(state, |runtime| Ok(runtime.set_noise_settings(settings)))
}

#[tauri::command]
fn get_effect_parameters(
    state: State<'_, AudioRuntimeState>,
) -> Result<EffectParameters, AudioDeviceError> {
    with_audio_runtime(state, |runtime| Ok(runtime.effect_parameters()))
}

#[tauri::command]
fn set_effect_parameters(
    parameters: EffectParameters,
    state: State<'_, AudioRuntimeState>,
) -> Result<EffectParameters, AudioDeviceError> {
    with_audio_runtime(state, |runtime| {
        Ok(runtime.set_effect_parameters(parameters))
    })
}

#[tauri::command]
fn reset_effect_parameters(
    state: State<'_, AudioRuntimeState>,
) -> Result<EffectParameters, AudioDeviceError> {
    with_audio_runtime(state, |runtime| {
        Ok(runtime.set_effect_parameters(EffectParameters::default()))
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AppliedPreset {
    preset: VoicePreset,
    parameters: EffectParameters,
}

#[tauri::command]
fn get_builtin_presets(registry: State<'_, PresetRegistry>) -> Vec<VoicePreset> {
    registry.all().to_vec()
}

#[tauri::command]
fn get_all_presets(
    registry: State<'_, PresetRegistry>,
    users: State<'_, UserPresetState>,
) -> Result<Vec<VoicePreset>, AudioDeviceError> {
    let mut result = registry.all().to_vec();
    let users = users
        .lock()
        .map_err(|_| AudioDeviceError::backend("User preset state lock was poisoned"))?;
    result.extend_from_slice(users.all());
    Ok(result)
}
#[tauri::command]
fn get_preset_warnings(users: State<'_, UserPresetState>) -> Result<Vec<String>, AudioDeviceError> {
    Ok(users
        .lock()
        .map_err(|_| AudioDeviceError::backend("User preset state lock was poisoned"))?
        .warnings()
        .to_vec())
}
fn builtin_ids(registry: &PresetRegistry) -> Vec<&str> {
    registry.all().iter().map(|p| p.id.as_str()).collect()
}
#[tauri::command]
fn create_user_preset(
    preset: VoicePreset,
    registry: State<'_, PresetRegistry>,
    users: State<'_, UserPresetState>,
) -> Result<VoicePreset, AudioDeviceError> {
    let ids = builtin_ids(&registry);
    users
        .lock()
        .map_err(|_| AudioDeviceError::backend("User preset state lock was poisoned"))?
        .create(preset, &ids)
        .map_err(AudioDeviceError::backend)
}
#[tauri::command]
fn update_user_preset(
    preset: VoicePreset,
    users: State<'_, UserPresetState>,
) -> Result<VoicePreset, AudioDeviceError> {
    users
        .lock()
        .map_err(|_| AudioDeviceError::backend("User preset state lock was poisoned"))?
        .update(preset)
        .map_err(AudioDeviceError::backend)
}
#[tauri::command]
fn duplicate_preset(
    id: String,
    registry: State<'_, PresetRegistry>,
    users: State<'_, UserPresetState>,
) -> Result<VoicePreset, AudioDeviceError> {
    let mut users = users
        .lock()
        .map_err(|_| AudioDeviceError::backend("User preset state lock was poisoned"))?;
    let source = registry
        .get(&id)
        .ok()
        .cloned()
        .or_else(|| users.get(&id).ok().cloned())
        .ok_or_else(|| AudioDeviceError::backend(format!("Preset not found: {id}")))?;
    let ids = builtin_ids(&registry);
    users
        .duplicate(&source, &ids)
        .map_err(AudioDeviceError::backend)
}
#[tauri::command]
fn delete_user_preset(
    id: String,
    registry: State<'_, PresetRegistry>,
    users: State<'_, UserPresetState>,
) -> Result<(), AudioDeviceError> {
    if registry.get(&id).is_ok() {
        return Err(AudioDeviceError::backend(
            "Built-in presets cannot be deleted",
        ));
    }
    users
        .lock()
        .map_err(|_| AudioDeviceError::backend("User preset state lock was poisoned"))?
        .delete(&id)
        .map_err(AudioDeviceError::backend)
}
#[tauri::command]
fn set_preset_favorite(
    id: String,
    favorite: bool,
    users: State<'_, UserPresetState>,
) -> Result<VoicePreset, AudioDeviceError> {
    users
        .lock()
        .map_err(|_| AudioDeviceError::backend("User preset state lock was poisoned"))?
        .favorite(&id, favorite)
        .map_err(AudioDeviceError::backend)
}
#[tauri::command]
fn import_user_preset(
    path: PathBuf,
    registry: State<'_, PresetRegistry>,
    users: State<'_, UserPresetState>,
) -> Result<VoicePreset, AudioDeviceError> {
    let ids = builtin_ids(&registry);
    users
        .lock()
        .map_err(|_| AudioDeviceError::backend("User preset state lock was poisoned"))?
        .import(&path, &ids)
        .map_err(AudioDeviceError::backend)
}
#[tauri::command]
fn export_user_preset(
    id: String,
    path: PathBuf,
    registry: State<'_, PresetRegistry>,
    users: State<'_, UserPresetState>,
) -> Result<(), AudioDeviceError> {
    if let Ok(preset) = registry.get(&id) {
        return presets::import_export::export(&path, preset).map_err(AudioDeviceError::backend);
    }
    users
        .lock()
        .map_err(|_| AudioDeviceError::backend("User preset state lock was poisoned"))?
        .export(&id, &path)
        .map_err(AudioDeviceError::backend)
}

#[tauri::command]
fn apply_preset(
    id: String,
    registry: State<'_, PresetRegistry>,
    users: State<'_, UserPresetState>,
    state: State<'_, AudioRuntimeState>,
) -> Result<AppliedPreset, AudioDeviceError> {
    let preset = registry
        .get(&id)
        .ok()
        .cloned()
        .or_else(|| users.lock().ok()?.get(&id).ok().cloned())
        .ok_or_else(|| AudioDeviceError::backend(format!("Preset not found: {id}")))?;
    validate_preset(&preset).map_err(AudioDeviceError::backend)?;
    let parameters = with_audio_runtime(state, |runtime| {
        let mut volume = runtime.volume_settings();
        volume.input_percent = preset.parameters.input_gain_percent.round() as u8;
        volume.output_percent = preset.parameters.output_gain_percent.round() as u8;
        runtime.set_volume_settings(volume);
        let mut noise = runtime.noise_settings();
        noise.enabled = preset.parameters.noise_suppression;
        noise.suppression_strength = preset.parameters.suppression_strength;
        noise.gate_enabled = preset.parameters.noise_gate;
        noise.gate_threshold_dbfs = preset.parameters.gate_threshold_dbfs;
        noise.limiter_enabled = preset.parameters.limiter_enabled;
        noise.limiter_ceiling_dbfs = preset.parameters.limiter_ceiling_dbfs;
        runtime.set_noise_settings(noise);
        Ok(runtime.apply_preset(&preset.id, preset.effect_parameters()))
    })?;
    Ok(AppliedPreset { preset, parameters })
}

#[tauri::command]
fn preview_preset(
    preset: VoicePreset,
    state: State<'_, AudioRuntimeState>,
) -> Result<EffectParameters, AudioDeviceError> {
    validate_preset(&preset).map_err(AudioDeviceError::backend)?;
    with_audio_runtime(state, |runtime| {
        let mut volume = runtime.volume_settings();
        volume.input_percent = preset.parameters.input_gain_percent.round() as u8;
        volume.output_percent = preset.parameters.output_gain_percent.round() as u8;
        runtime.set_volume_settings(volume);
        let mut noise = runtime.noise_settings();
        noise.enabled = preset.parameters.noise_suppression;
        noise.suppression_strength = preset.parameters.suppression_strength;
        noise.gate_enabled = preset.parameters.noise_gate;
        noise.gate_threshold_dbfs = preset.parameters.gate_threshold_dbfs;
        noise.limiter_enabled = preset.parameters.limiter_enabled;
        noise.limiter_ceiling_dbfs = preset.parameters.limiter_ceiling_dbfs;
        runtime.set_noise_settings(noise);
        Ok(runtime.preview_dsp_preset(preset.effect_parameters()))
    })
}

#[tauri::command]
fn get_active_preset_id(
    state: State<'_, AudioRuntimeState>,
) -> Result<Option<String>, AudioDeviceError> {
    with_audio_runtime(state, |runtime| {
        Ok(runtime.active_preset_id().map(str::to_owned))
    })
}

#[tauri::command]
fn apply_builtin_preset(
    id: String,
    registry: State<'_, PresetRegistry>,
    state: State<'_, AudioRuntimeState>,
) -> Result<AppliedPreset, AudioDeviceError> {
    let preset = registry
        .get(&id)
        .map_err(AudioDeviceError::backend)?
        .clone();
    validate_preset(&preset).map_err(AudioDeviceError::backend)?;
    let requested = preset.effect_parameters();
    let parameters = with_audio_runtime(state, |runtime| {
        Ok(runtime.apply_preset(&preset.id, requested))
    })?;
    Ok(AppliedPreset { preset, parameters })
}

#[tauri::command]
fn reset_to_natural_preset(
    registry: State<'_, PresetRegistry>,
    state: State<'_, AudioRuntimeState>,
) -> Result<AppliedPreset, AudioDeviceError> {
    let preset = registry
        .get("natural")
        .map_err(AudioDeviceError::backend)?
        .clone();
    let parameters = with_audio_runtime(state, |runtime| {
        Ok(runtime.apply_preset(&preset.id, preset.effect_parameters()))
    })?;
    Ok(AppliedPreset { preset, parameters })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let updater = if let Some(public_key) =
        option_env!("VOICEMORPH_UPDATER_PUBLIC_KEY").filter(|value| !value.trim().is_empty())
    {
        tauri_plugin_updater::Builder::new().pubkey(public_key)
    } else {
        tauri_plugin_updater::Builder::new()
    };
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .plugin(updater.build())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() == ShortcutState::Pressed
                        && let Some(action) = hotkeys::manager::action_from_event(app, shortcut)
                    {
                        application::dispatch(app, action);
                    } else if event.state() == ShortcutState::Pressed
                        && let Some(id) = soundboard::hotkeys::sound_from_event(app, shortcut)
                        && let Some(runtime) = app.try_state::<AudioRuntimeState>()
                        && let Ok(mut runtime) = runtime.lock()
                    {
                        let _ = runtime.play_sound(&id);
                    }
                })
                .build(),
        )
        .setup(|app| {
            let icon = tauri::image::Image::new_owned(
                include_bytes!("../icons/window-icon.rgba").to_vec(),
                128,
                128,
            );
            for window in app.webview_windows().values() {
                window.set_icon(icon.clone())?;
            }
            let preferences_path = app.path().app_config_dir()?.join("audio-devices.json");
            let volume_path = app.path().app_config_dir()?.join("volume-settings.json");
            let volume_settings = gain::load(&volume_path).unwrap_or_default();
            let noise_path = app.path().app_config_dir()?.join("noise-settings.json");
            let noise_settings = noise::load(&noise_path).unwrap_or_default();
            let recordings_dir = app.path().app_cache_dir()?.join("recordings");
            let user_presets_dir = app.path().app_data_dir()?.join("presets");
            let hotkey_path = app.path().app_config_dir()?.join("hotkeys.json");
            let soundboard_path = app
                .path()
                .app_data_dir()?
                .join("soundboard")
                .join("library.json");
            let profiles_path = app
                .path()
                .app_config_dir()?
                .join("application-profiles.json");
            let backup_safety_path = app
                .path()
                .app_config_dir()?
                .join("backup-safety")
                .join("latest.json");
            let ai_models_dir = app.path().app_data_dir()?.join("ai-models");
            let hotkey_configuration = hotkeys::config::load(&hotkey_path).unwrap_or_default();
            let routing_path = app.path().app_config_dir()?.join("audio-routing.json");
            let mut routing_configuration =
                routing::load_configuration(&routing_path).unwrap_or_default();
            let mut device_service =
                AudioDeviceService::new(platform::WindowsAudioDeviceProvider, preferences_path)?;
            if let Some(id) = routing_configuration.output_device_id.as_deref() {
                let snapshot = device_service.refresh()?;
                let match_device = snapshot
                    .output_devices
                    .iter()
                    .find(|device| device.id == id)
                    .or_else(|| {
                        routing_configuration
                            .output_device_fingerprint
                            .as_deref()
                            .and_then(|fingerprint| {
                                snapshot
                                    .output_devices
                                    .iter()
                                    .find(|device| device.fingerprint == fingerprint)
                            })
                    });
                if let Some(device) = match_device {
                    routing_configuration.output_device_id = Some(device.id.clone());
                    routing_configuration.output_device_fingerprint =
                        Some(device.fingerprint.clone());
                } else {
                    routing_configuration = RoutingConfiguration::default();
                    let _ = routing::save_configuration(&routing_path, &routing_configuration);
                }
            }
            if routing_configuration.output_device_id.is_none() {
                let snapshot = device_service.refresh()?;
                if let Some(device) = snapshot
                    .output_devices
                    .iter()
                    .find(|device| routing::cable::is_endpoint(&device.name, true))
                {
                    routing_configuration.output_device_id = Some(device.id.clone());
                    routing_configuration.output_device_fingerprint =
                        Some(device.fingerprint.clone());
                    let _ = routing::save_configuration(&routing_path, &routing_configuration);
                }
            }
            app.manage(Mutex::new(device_service));
            let mut runtime =
                AudioStreamManager::with_settings(volume_settings, noise_settings, recordings_dir);
            runtime.ai.configure(
                app.path().app_data_dir()?.join("ai-runtime"),
                app.path().app_config_dir()?.join("ai-engine.json"),
            );
            runtime.configure_quality(app.path().app_config_dir()?.join("audio-quality.json"));
            let soundboard_repository =
                SoundboardRepository::load(soundboard_path).map_err(std::io::Error::other)?;
            runtime.set_soundboard_entries(soundboard_repository.list());
            runtime.set_routing_configuration(routing_configuration);
            app.manage(Mutex::new(runtime));
            app.manage(Mutex::new(soundboard_repository));
            app.manage(Mutex::new(
                AIModelManager::new(ai_models_dir).map_err(std::io::Error::other)?,
            ));
            app.manage(
                ai::packs::PackManager::new(app.path().app_data_dir()?.join("voice-packs"))
                    .map_err(std::io::Error::other)?,
            );
            app.manage(Mutex::new(
                ai::agents::AgentLibrary::load(
                    app.path().app_data_dir()?.join("agent-voices.json"),
                )
                .map_err(std::io::Error::other)?,
            ));
            app.manage(Mutex::new(
                EffectRegistry::built_in().map_err(std::io::Error::other)?,
            ));
            app.manage(Mutex::new(
                ProfileRepository::load(profiles_path).map_err(std::io::Error::other)?,
            ));
            app.manage(VolumeConfigPath(volume_path));
            app.manage(NoiseConfigPath(noise_path));
            app.manage(RoutingConfigPath(routing_path));
            app.manage(HotkeyConfigPath(hotkey_path));
            app.manage(BackupSafetyPath(backup_safety_path));
            app.manage(PresetRegistry::built_in().map_err(std::io::Error::other)?);
            app.manage(Mutex::new(
                UserPresetService::new(JsonPresetRepository::new(user_presets_dir))
                    .map_err(std::io::Error::other)?,
            ));
            let mut hotkey_manager = HotkeyManager::new(hotkey_configuration.clone());
            if let Err(error) = hotkey_manager.apply(app.handle(), hotkey_configuration) {
                eprintln!("Global shortcuts unavailable: {error}");
            }
            app.manage(Mutex::new(hotkey_manager));
            let mut soundboard_hotkeys = SoundboardHotkeys::new();
            if let Some(repository) = app.try_state::<SoundboardState>()
                && let Ok(repository) = repository.lock()
                && let Err(error) = soundboard_hotkeys.apply(app.handle(), &repository.list())
            {
                eprintln!("Soundboard shortcuts unavailable: {error}");
            }
            app.manage(Mutex::new(soundboard_hotkeys));
            tray::manager::install(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            let preferences = window.try_state::<HotkeyState>().and_then(|state| {
                state
                    .lock()
                    .ok()
                    .map(|manager| manager.configuration().tray)
            });
            let Some(preferences) = preferences else {
                return;
            };
            match event {
                tauri::WindowEvent::CloseRequested { api, .. } if preferences.close_to_tray => {
                    api.prevent_close();
                    let _ = window.hide();
                    tray::manager::refresh(window.app_handle());
                }
                tauri::WindowEvent::Resized(_)
                    if preferences.minimize_to_tray && window.is_minimized().unwrap_or(false) =>
                {
                    let _ = window.hide();
                    tray::manager::refresh(window.app_handle());
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_app_status,
            get_update_configuration,
            get_audio_diagnostics,
            export_audio_diagnostics,
            get_input_devices,
            get_output_devices,
            get_default_devices,
            select_input_device,
            select_output_device,
            refresh_audio_devices,
            get_virtual_output_devices,
            get_cable_status,
            repair_cable_driver,
            get_routing_configuration,
            select_virtual_output_device,
            get_routing_status,
            start_virtual_routing,
            stop_virtual_routing,
            open_windows_sound_settings,
            get_hotkey_configuration,
            set_hotkey_configuration,
            reset_hotkey_configuration,
            start_monitoring,
            pause_monitoring,
            resume_monitoring,
            stop_monitoring,
            get_recording_status,
            start_recording,
            stop_recording,
            play_recording,
            stop_playback,
            set_hear_myself,
            export_recording,
            delete_recording,
            get_audio_runtime_status,
            render_voice_preview,
            render_ai_voice_preview,
            get_audio_quality,
            set_audio_quality,
            get_stage_capture_status,
            start_stage_capture,
            stop_stage_capture,
            get_volume_settings,
            set_volume_settings,
            preview_volume_settings,
            get_noise_settings,
            preview_noise_settings,
            set_noise_settings,
            get_effect_parameters,
            set_effect_parameters,
            reset_effect_parameters,
            get_builtin_presets,
            get_all_presets,
            get_preset_warnings,
            create_user_preset,
            update_user_preset,
            duplicate_preset,
            delete_user_preset,
            set_preset_favorite,
            import_user_preset,
            export_user_preset,
            apply_preset,
            preview_preset,
            get_active_preset_id,
            apply_builtin_preset,
            reset_to_natural_preset,
            get_plugins,
            get_registered_effects,
            set_plugin_enabled,
            get_soundboard_sounds,
            add_sound,
            update_sound,
            remove_sound,
            play_sound,
            stop_sound,
            get_application_profiles,
            save_application_profile,
            delete_application_profile,
            apply_application_profile,
            export_all_settings,
            export_all_presets,
            import_all_presets,
            preview_backup,
            restore_backup,
            get_sync_status,
            compare_agent_voice,
            calibrate_agent_voice,
            get_voice_pack_status,
            cancel_voice_pack,
            inspect_hf_voice,
            install_voice_pack,
            reset_agent_recommendations,
            get_agent_voices,
            assign_agent_voice,
            remove_agent_voice,
            start_agent_voice,
            get_ai_models,
            get_ai_provider_status,
            add_ai_model,
            inspect_voice_model,
            register_raw_voice_model,
            remove_ai_model,
            set_ai_model_enabled,
            get_ai_engine_status,
            detect_ai_hardware,
            install_recommended_ai_runtime,
            install_official_ai_voice,
            set_ai_engine_config,
            start_ai_conversion,
            stop_ai_conversion,
            select_classic_voice,
            install_ai_runtime,
            cancel_ai_runtime_install,
            uninstall_ai_runtime,
            rollback_ai_runtime
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit)
                && let Some(state) = app.try_state::<AudioRuntimeState>()
                && let Ok(mut audio) = state.lock()
            {
                audio
                    .ai
                    .install_cancel
                    .store(true, std::sync::atomic::Ordering::Release);
                audio.ai.stop();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_exposes_product_metadata() {
        let status = get_app_status();
        assert_eq!(status.app_name, "VoiceMorph Studio");
        assert_eq!(status.version, env!("CARGO_PKG_VERSION"));
        assert!(!status.audio_engine_ready);
    }

    #[test]
    fn updater_configuration_fails_closed_without_release_key() {
        let configuration = get_update_configuration();
        assert!(configuration.signature_verification_required);
        assert!(!configuration.allow_downgrades);
        assert!(configuration.endpoint.starts_with("https://"));
        if option_env!("VOICEMORPH_UPDATER_PUBLIC_KEY").is_none() {
            assert!(!configuration.configured);
        }
    }
}
