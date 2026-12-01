//! Exact standard VB-CABLE endpoint pairing, separate from generic virtual routing.
use crate::audio::devices::AudioDeviceSnapshot;
use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CableStatus {
    pub state: &'static str,
    pub render_id: Option<String>,
    pub capture_id: Option<String>,
    pub message: &'static str,
}

pub fn is_endpoint(name: &str, render: bool) -> bool {
    let name = name.to_ascii_lowercase();
    name.starts_with(if render {
        "cable input ("
    } else {
        "cable output ("
    }) && name.contains("vb-audio virtual cable")
}

pub fn status(snapshot: &AudioDeviceSnapshot) -> CableStatus {
    let render = snapshot
        .output_devices
        .iter()
        .find(|d| is_endpoint(&d.name, true));
    let capture = snapshot
        .input_devices
        .iter()
        .find(|d| is_endpoint(&d.name, false));
    let (state, message) = match (render.is_some(), capture.is_some()) {
        (true, true) => (
            "ready",
            "Select CABLE Output as the microphone in Discord or OBS.",
        ),
        (false, false) => (
            "driverMissing",
            "Run the VoiceMorph installer and choose VB-CABLE installation, then restart Windows.",
        ),
        _ => (
            "deviceError",
            "The VB-CABLE endpoint pair is incomplete. Restart Windows, then rescan before repairing.",
        ),
    };
    CableStatus {
        state,
        render_id: render.map(|d| d.id.clone()),
        capture_id: capture.map(|d| d.id.clone()),
        message,
    }
}

pub fn restart_pending() -> bool {
    #[cfg(windows)]
    {
        let Some(program_data) = std::env::var_os("ProgramData") else {
            return false;
        };
        let marker = std::path::PathBuf::from(program_data).join("VoiceMorph/vbcable-restart.json");
        let installed = std::fs::read(marker)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
            .and_then(|v| v.get("installedAt").and_then(|v| v.as_u64()));
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        // SAFETY: GetTickCount64 takes no pointers and returns system uptime.
        let uptime =
            unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() } / 1000;
        installed.is_some_and(|at| at >= now.saturating_sub(uptime) && at <= now)
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::devices::{AudioDeviceInfo, DeviceKind, DeviceSelection};
    fn endpoint(render: bool) -> AudioDeviceInfo {
        AudioDeviceInfo {
            id: if render { "render" } else { "capture" }.into(),
            name: format!(
                "CABLE {} (VB-Audio Virtual Cable)",
                if render { "Input" } else { "Output" }
            ),
            kind: if render {
                DeviceKind::Output
            } else {
                DeviceKind::Input
            },
            is_default: false,
            sample_rate: Some(48_000),
            channels: Some(2),
            sample_format: None,
            buffer_capability: None,
            fingerprint: "cable".into(),
        }
    }
    #[test]
    fn requires_both_endpoint_directions_before_ready() {
        let selection = DeviceSelection {
            selected_id: None,
            fell_back: false,
            message: None,
        };
        let mut snapshot = AudioDeviceSnapshot {
            input_devices: vec![],
            output_devices: vec![],
            input_selection: selection.clone(),
            output_selection: selection,
        };
        assert_eq!(status(&snapshot).state, "driverMissing");
        snapshot.output_devices.push(endpoint(true));
        assert_eq!(status(&snapshot).state, "deviceError");
        snapshot.input_devices.push(endpoint(false));
        let ready = status(&snapshot);
        assert_eq!(ready.state, "ready");
        assert_eq!(ready.render_id.as_deref(), Some("render"));
        assert_eq!(ready.capture_id.as_deref(), Some("capture"));
    }
    #[test]
    fn excludes_additional_cables_and_wrong_direction() {
        assert!(is_endpoint("CABLE Input (VB-Audio Virtual Cable)", true));
        assert!(is_endpoint("CABLE Output (VB-Audio Virtual Cable)", false));
        assert!(!is_endpoint("CABLE-A Input (VB-Audio Cable A)", true));
        assert!(!is_endpoint("CABLE Output (VB-Audio Virtual Cable)", true));
        assert!(!is_endpoint("CABLE Input (Unrelated device)", true));
    }
}
