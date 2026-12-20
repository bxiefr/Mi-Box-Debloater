use std::fs;
use std::path::PathBuf;
use std::process::Command;

/// İndirilen yeni binary'nin yolunu alır, mevcut exe ile değiştirip yeniden başlatır.
pub fn apply_update_and_restart(downloaded_path: PathBuf) -> Result<(), String> {
    let current_exe = std::env::current_exe().map_err(|e| e.to_string())?;

    #[cfg(windows)]
    {
        let script = current_exe.with_extension("update.bat");
        let pid = std::process::id();
        let bat = format!(
            "@echo off\r\n\
             :wait\r\n\
             tasklist /FI \"PID eq {pid}\" | find \"{pid}\" >nul\r\n\
             if not errorlevel 1 (timeout /t 1 /nobreak >nul & goto wait)\r\n\
             move /Y \"{}\" \"{}\"\r\n\
             start \"\" \"{}\"\r\n\
             del \"%~f0\"\r\n",
            downloaded_path.display(),
            current_exe.display(),
            current_exe.display(),
        );
        fs::write(&script, bat).map_err(|e| e.to_string())?;
        Command::new("cmd")
            .args(["/C", script.to_str().unwrap_or_default()])
            .spawn()
            .map_err(|e| e.to_string())?;
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&downloaded_path, fs::Permissions::from_mode(0o755))
            .map_err(|e| e.to_string())?;
        fs::rename(&downloaded_path, &current_exe).map_err(|e| e.to_string())?;
        Command::new(&current_exe).spawn().map_err(|e| e.to_string())?;
    }

    std::process::exit(0);
}
