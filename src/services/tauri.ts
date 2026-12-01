import { invoke as tauriInvoke, isTauri } from "@tauri-apps/api/core";

function invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauri())
    return Promise.reject(
      new Error("Desktop audio bridge unavailable. Open VoiceMorph Studio in the desktop app."),
    );
  return tauriInvoke<T>(command, args);
}
import type { AppStatus, UpdateConfiguration } from "../types/app";
import type { VoicePresetSummary } from "../types/preset";
import type { HotkeyConfiguration } from "../types/hotkeys";
import type { EffectDescriptor, PluginStatus, SoundEntry } from "../types/soundboard";
import type { ApplicationProfile } from "../types/profiles";
import type { BackupPreview, RestoreMode, SyncStatus } from "../types/backup";
import type { AIModelStatus, AIProviderStatus } from "../types/ai";
import type { AIEngineConfig, AIEngineStatus } from "../types/ai";
import type {
  AudioDevice,
  AudioDiagnosticsReport,
  AudioDeviceSnapshot,
  AudioRuntimeStatus,
  DefaultDevices,
  EffectParameters,
  VolumeSettings,
  NoiseSettings,
  RecordingSource,
  RecordingStatus,
  RoutingConfiguration,
  RoutingStatus,
  VirtualOutputDevice,
} from "../types/audio";

export function getAppStatus(): Promise<AppStatus> {
  return invoke<AppStatus>("get_app_status");
}

export const getUpdateConfiguration = () => invoke<UpdateConfiguration>("get_update_configuration");

export const getAudioDiagnostics = () => invoke<AudioDiagnosticsReport>("get_audio_diagnostics");
export const exportAudioDiagnostics = (path: string) =>
  invoke<void>("export_audio_diagnostics", { path });

export function getVolumeSettings(): Promise<VolumeSettings> {
  return invoke<VolumeSettings>("get_volume_settings");
}

export function previewVolumeSettings(settings: VolumeSettings): Promise<VolumeSettings> {
  return invoke<VolumeSettings>("preview_volume_settings", { settings });
}

export function setVolumeSettings(settings: VolumeSettings): Promise<VolumeSettings> {
  return invoke<VolumeSettings>("set_volume_settings", { settings });
}
export function getNoiseSettings(): Promise<NoiseSettings> {
  return invoke("get_noise_settings");
}
export function previewNoiseSettings(settings: NoiseSettings): Promise<NoiseSettings> {
  return invoke("preview_noise_settings", { settings });
}
export function setNoiseSettings(settings: NoiseSettings): Promise<NoiseSettings> {
  return invoke("set_noise_settings", { settings });
}

export function getInputDevices(): Promise<AudioDevice[]> {
  return invoke<AudioDevice[]>("get_input_devices");
}

export function getOutputDevices(): Promise<AudioDevice[]> {
  return invoke<AudioDevice[]>("get_output_devices");
}

export function getDefaultDevices(): Promise<DefaultDevices> {
  return invoke<DefaultDevices>("get_default_devices");
}

export function refreshAudioDevices(): Promise<AudioDeviceSnapshot> {
  return invoke<AudioDeviceSnapshot>("refresh_audio_devices");
}

export function selectInputDevice(id: string): Promise<AudioDeviceSnapshot> {
  return invoke<AudioDeviceSnapshot>("select_input_device", { id });
}

export function selectOutputDevice(id: string): Promise<AudioDeviceSnapshot> {
  return invoke<AudioDeviceSnapshot>("select_output_device", { id });
}

export function startMonitoring(
  inputDeviceId: string,
  outputDeviceId: string,
): Promise<AudioRuntimeStatus> {
  return invoke<AudioRuntimeStatus>("start_monitoring", { inputDeviceId, outputDeviceId });
}

export function pauseMonitoring(): Promise<AudioRuntimeStatus> {
  return invoke<AudioRuntimeStatus>("pause_monitoring");
}

export function resumeMonitoring(): Promise<AudioRuntimeStatus> {
  return invoke<AudioRuntimeStatus>("resume_monitoring");
}

export function stopMonitoring(): Promise<AudioRuntimeStatus> {
  return invoke<AudioRuntimeStatus>("stop_monitoring");
}

export function getAudioRuntimeStatus(): Promise<AudioRuntimeStatus> {
  return invoke<AudioRuntimeStatus>("get_audio_runtime_status");
}

export function getEffectParameters(): Promise<EffectParameters> {
  return invoke<EffectParameters>("get_effect_parameters");
}

export function setEffectParameters(parameters: EffectParameters): Promise<EffectParameters> {
  return invoke<EffectParameters>("set_effect_parameters", { parameters });
}

export function resetEffectParameters(): Promise<EffectParameters> {
  return invoke<EffectParameters>("reset_effect_parameters");
}

export interface AppliedPreset {
  preset: VoicePresetSummary;
  parameters: EffectParameters;
}
export interface VoicePreview {
  wav: number[];
  peak: number;
  rms: number;
  fullScaleSamples: number;
  frames: number;
  sampleRate: number;
  processingMs: number;
}
export const renderVoicePreview = (
  presetId: string,
  sourcePath: string,
  consentConfirmed: boolean,
  parameters?: EffectParameters,
) =>
  invoke<VoicePreview>("render_voice_preview", {
    presetId,
    sourcePath,
    consentConfirmed,
    parameters,
  });
export const renderAIVoicePreview = (sourcePath: string, consentConfirmed: boolean) =>
  invoke<VoicePreview>("render_ai_voice_preview", { sourcePath, consentConfirmed });

export function getBuiltinPresets(): Promise<VoicePresetSummary[]> {
  return invoke<VoicePresetSummary[]>("get_builtin_presets");
}
export const getAllPresets = () => invoke<VoicePresetSummary[]>("get_all_presets");
export const getPresetWarnings = () => invoke<string[]>("get_preset_warnings");
export const createUserPreset = (preset: VoicePresetSummary) =>
  invoke<VoicePresetSummary>("create_user_preset", { preset });
export const updateUserPreset = (preset: VoicePresetSummary) =>
  invoke<VoicePresetSummary>("update_user_preset", { preset });
export const duplicatePreset = (id: string) =>
  invoke<VoicePresetSummary>("duplicate_preset", { id });
export const deleteUserPreset = (id: string) => invoke<void>("delete_user_preset", { id });
export const setPresetFavorite = (id: string, favorite: boolean) =>
  invoke<VoicePresetSummary>("set_preset_favorite", { id, favorite });
export const importUserPreset = (path: string) =>
  invoke<VoicePresetSummary>("import_user_preset", { path });
export const exportUserPreset = (id: string, path: string) =>
  invoke<void>("export_user_preset", { id, path });
export const applyPreset = (id: string) => invoke<AppliedPreset>("apply_preset", { id });
export const previewPreset = (preset: VoicePresetSummary) =>
  invoke<EffectParameters>("preview_preset", { preset });

export function getActivePresetId(): Promise<string | null> {
  return invoke<string | null>("get_active_preset_id");
}

export function applyBuiltinPreset(id: string): Promise<AppliedPreset> {
  return invoke<AppliedPreset>("apply_builtin_preset", { id });
}

export function resetToNaturalPreset(): Promise<AppliedPreset> {
  return invoke<AppliedPreset>("reset_to_natural_preset");
}

export const getRecordingStatus = () => invoke<RecordingStatus>("get_recording_status");
export const startRecording = () => invoke<RecordingStatus>("start_recording");
export const stopRecording = () => invoke<RecordingStatus>("stop_recording");
export const playRecording = (source: RecordingSource) =>
  invoke<RecordingStatus>("play_recording", { source });
export const stopPlayback = () => invoke<RecordingStatus>("stop_playback");
export const setHearMyself = (enabled: boolean) =>
  invoke<RecordingStatus>("set_hear_myself", { enabled });
export const exportRecording = (source: RecordingSource, path: string) =>
  invoke<RecordingStatus>("export_recording", { source, path });
export const deleteRecording = () => invoke<RecordingStatus>("delete_recording");

export const getVirtualOutputDevices = () =>
  invoke<VirtualOutputDevice[]>("get_virtual_output_devices");
export const getRoutingConfiguration = () =>
  invoke<RoutingConfiguration>("get_routing_configuration");
export const selectVirtualOutputDevice = (id: string) =>
  invoke<RoutingConfiguration>("select_virtual_output_device", { id });
export const getRoutingStatus = () => invoke<RoutingStatus>("get_routing_status");
export interface CableStatus {
  state: "ready" | "driverMissing" | "installationRequired" | "restartRequired" | "deviceError";
  renderId: string | null;
  captureId: string | null;
  message: string;
}
export const getCableStatus = () => invoke<CableStatus>("get_cable_status");
export const repairCableDriver = () => invoke<void>("repair_cable_driver");
export const startVirtualRouting = () => invoke<RoutingStatus>("start_virtual_routing");
export const stopVirtualRouting = () => invoke<RoutingStatus>("stop_virtual_routing");
export const openWindowsSoundSettings = () => invoke<void>("open_windows_sound_settings");
export const getHotkeyConfiguration = () => invoke<HotkeyConfiguration>("get_hotkey_configuration");
export const setHotkeyConfiguration = (configuration: HotkeyConfiguration) =>
  invoke<HotkeyConfiguration>("set_hotkey_configuration", { configuration });
export const resetHotkeyConfiguration = () =>
  invoke<HotkeyConfiguration>("reset_hotkey_configuration");
export const getPlugins = () => invoke<PluginStatus[]>("get_plugins");
export const getRegisteredEffects = () => invoke<EffectDescriptor[]>("get_registered_effects");
export const setPluginEnabled = (id: string, enabled: boolean) =>
  invoke<PluginStatus>("set_plugin_enabled", { id, enabled });
export const getSoundboardSounds = () => invoke<SoundEntry[]>("get_soundboard_sounds");
export const addSound = (filePath: string, name: string) =>
  invoke<SoundEntry>("add_sound", { filePath, name });
export const updateSound = (entry: SoundEntry) => invoke<SoundEntry>("update_sound", { entry });
export const removeSound = (id: string) => invoke<void>("remove_sound", { id });
export const playSound = (id: string) => invoke<void>("play_sound", { id });
export const stopSound = (id?: string) => invoke<void>("stop_sound", { id: id ?? null });
export const getApplicationProfiles = () =>
  invoke<ApplicationProfile[]>("get_application_profiles");
export const saveApplicationProfile = (profile: ApplicationProfile) =>
  invoke<ApplicationProfile>("save_application_profile", { profile });
export const deleteApplicationProfile = (id: string) =>
  invoke<void>("delete_application_profile", { id });
export const applyApplicationProfile = (profileId: string) =>
  invoke<ApplicationProfile>("apply_application_profile", { profileId });
export const exportAllSettings = (path: string) => invoke<void>("export_all_settings", { path });
export const previewBackup = (path: string) => invoke<BackupPreview>("preview_backup", { path });
export const restoreBackup = (path: string, mode: RestoreMode) =>
  invoke<BackupPreview>("restore_backup", { path, mode });
export const exportAllPresets = (path: string) => invoke<void>("export_all_presets", { path });
export const importAllPresets = (path: string, mode: RestoreMode) =>
  invoke<number>("import_all_presets", { path, mode });
export const getSyncStatus = () => invoke<SyncStatus>("get_sync_status");
export const getAIModels = () => invoke<AIModelStatus[]>("get_ai_models");
export const getAIProviderStatus = () => invoke<AIProviderStatus>("get_ai_provider_status");
export const addAIModel = (manifestPath: string, modelPath: string, rightsConfirmed = false) =>
  invoke<AIModelStatus>("add_ai_model", { manifestPath, modelPath, rightsConfirmed });
export const removeAIModel = (id: string) => invoke<void>("remove_ai_model", { id });
export const setAIModelEnabled = (id: string, enabled: boolean) =>
  invoke<AIProviderStatus>("set_ai_model_enabled", { id, enabled });
export const getAIEngineStatus = () => invoke<AIEngineStatus>("get_ai_engine_status");
export const detectAIHardware = () => invoke<AIEngineStatus>("detect_ai_hardware");
export const installRecommendedAIRuntime = () =>
  invoke<AIEngineStatus>("install_recommended_ai_runtime");
export const installOfficialAIVoice = (rightsConfirmed: boolean) =>
  invoke<AIEngineStatus>("install_official_ai_voice", { rightsConfirmed });
export const setAIEngineConfig = (config: AIEngineConfig) =>
  invoke<AIEngineStatus>("set_ai_engine_config", { config });
export const startAIConversion = (modelId: string) =>
  invoke<AIEngineStatus>("start_ai_conversion", { modelId });
export const stopAIConversion = () => invoke<AIEngineStatus>("stop_ai_conversion");
export const getAudioQuality = () =>
  invoke<import("../types/audio").AudioQualitySettings>("get_audio_quality");
export const setAudioQuality = (settings: import("../types/audio").AudioQualitySettings) =>
  invoke<import("../types/audio").AudioQualitySettings>("set_audio_quality", { settings });
export const getStageCaptureStatus = () =>
  invoke<import("../types/audio").StageCaptureStatus>("get_stage_capture_status");
export const startStageCapture = (
  stages: import("../types/audio").AudioCaptureStage[],
  seconds: number,
  consentConfirmed: boolean,
) =>
  invoke<import("../types/audio").StageCaptureStatus>("start_stage_capture", {
    stages,
    seconds,
    consentConfirmed,
  });
export const stopStageCapture = () =>
  invoke<import("../types/audio").StageCaptureStatus>("stop_stage_capture");
export const selectClassicVoice = () => invoke<AIEngineStatus>("select_classic_voice");
export const installAIRuntime = (
  source: string,
  expectedSha256: string,
  publisherConfirmed: boolean,
) => invoke<AIEngineStatus>("install_ai_runtime", { source, expectedSha256, publisherConfirmed });
export const cancelAIRuntimeInstall = () => invoke<void>("cancel_ai_runtime_install");
export const rollbackAIRuntime = () => invoke<AIEngineStatus>("rollback_ai_runtime");
export const uninstallAIRuntime = () => invoke<AIEngineStatus>("uninstall_ai_runtime");

export const getAgentVoices = () => invoke<import("../types/ai").AgentVoice[]>("get_agent_voices");
export const assignAgentVoice = (agentId: string, binding: import("../types/ai").AgentBinding) =>
  invoke<void>("assign_agent_voice", { agentId, binding });
export const removeAgentVoice = (agentId: string) =>
  invoke<void>("remove_agent_voice", { agentId });
export const startAgentVoice = (agentId: string) =>
  invoke<AIEngineStatus>("start_agent_voice", { agentId });
export const compareAgentVoice = (agentId: string, sourcePath: string, consentConfirmed: boolean) =>
  invoke<import("../types/ai").AgentComparison>("compare_agent_voice", {
    agentId,
    sourcePath,
    consentConfirmed,
  });
export const calibrateAgentVoice = (
  agentId: string,
  sourcePath: string,
  consentConfirmed: boolean,
) =>
  invoke<import("../types/ai").VoiceAnalysis>("calibrate_agent_voice", {
    agentId,
    sourcePath,
    consentConfirmed,
  });

export interface NeuralInspection {
  compatibility: "candidate" | "incompatible";
  issues: string[];
  sha256: string;
  metadata: Record<string, string>;
  inputs: { name: string; elementType: number; shape: string[] }[];
  outputs: { name: string; elementType: number; shape: string[] }[];
}
export const inspectVoiceModel = (modelPath: string) =>
  invoke<NeuralInspection>("inspect_voice_model", { modelPath });
export const registerRawVoiceModel = (
  modelPath: string,
  request: {
    name: string;
    sourceUrl: string;
    licenseUrl: string;
    attribution: string;
    rightsConfirmed: boolean;
    expectedSha256: string;
  },
) => invoke<AIModelStatus>("register_raw_voice_model", { modelPath, request });
export const getVoicePackStatus = () =>
  invoke<import("../types/ai").VoicePackStatus>("get_voice_pack_status");
export const inspectHFVoice = (url: string) =>
  invoke<import("../types/ai").VoicePackRemote>("inspect_hf_voice", { url });
export const installVoicePack = (request: import("../types/ai").VoicePackInstallRequest) =>
  invoke<import("../types/ai").VoicePackStatus>("install_voice_pack", { request });
export const cancelVoicePack = () => invoke<void>("cancel_voice_pack");
export const resetAgentRecommendations = (agentId: string) =>
  invoke<AIEngineStatus>("reset_agent_recommendations", { agentId });
