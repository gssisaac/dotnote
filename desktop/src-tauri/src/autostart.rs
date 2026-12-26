//! Start Dotnote when the user signs in.
//!
//! Windows stores this in the current-user Run key, which matches the NSIS
//! `installMode: currentUser` installer. Debug builds skip it so `tauri dev`
//! does not register a temporary binary.

const RUN_VALUE: &str = "Dotnote";

/// Register this executable to launch at sign-in. Release Windows builds only.
pub fn enable() {
    if cfg!(debug_assertions) {
        return;
    }
    #[cfg(windows)]
    if let Err(err) = enable_windows() {
        log::warn!("could not register Dotnote to start with Windows: {err}");
    }
}

#[cfg(windows)]
fn enable_windows() -> Result<(), String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let exe = std::env::current_exe().map_err(|e| format!("current exe: {e}"))?;
    let command = format!("\"{}\"", exe.display());
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = hkcu
        .create_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Run")
        .map_err(|e| format!("open Run key: {e}"))?;
    if key.get_value::<String, _>(RUN_VALUE).ok().as_deref() == Some(command.as_str()) {
        return Ok(());
    }
    key.set_value(RUN_VALUE, &command)
        .map_err(|e| format!("write Run value: {e}"))?;
    log::info!("Dotnote will start when Windows starts");
    Ok(())
}
