// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    #[cfg(windows)]
    {
        let mut args = std::env::args_os().skip(1);
        if args.next().as_deref() == Some(std::ffi::OsStr::new("--snapshot-audio-defaults")) {
            let result = args
                .next()
                .ok_or_else(|| "Missing snapshot path".to_owned())
                .and_then(|path| {
                    voicemorph_studio_lib::platform::write_audio_defaults(path.as_ref())
                });
            std::process::exit(i32::from(result.is_err()));
        }
    }
    voicemorph_studio_lib::run()
}
