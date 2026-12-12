//! Ensure-only startup entries. Plain install registers entries that run
//! ensure only, never run directly: one Windows task per binary with
//! logon and five-minute repeat triggers, and on Linux a oneshot startup
//! unit plus a five-minute timer. With no systemd user session, install
//! writes no unit, warns, and still starts once. Entry names are global
//! per binary, so a second root install rewrites the entries.

use std::path::Path;
use std::process::Command;

#[derive(Debug, PartialEq, Eq)]
pub enum Registered {
    Done,
    NoSession,
}

/// Platform command failure maps to install exit 4.
pub fn register(binary: &str, _root: &Path, exe: &Path, config: &Path) -> Result<Registered, i32> {
    #[cfg(windows)]
    {
        register_windows(binary, exe, config)
    }
    #[cfg(target_os = "linux")]
    {
        register_linux(binary, exe, config)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = (binary, _root, exe, config);
        Ok(Registered::NoSession)
    }
}

pub fn remove(binary: &str, root: &Path) -> Result<(), i32> {
    #[cfg(windows)]
    {
        remove_windows(binary, root)
    }
    #[cfg(target_os = "linux")]
    {
        remove_linux(binary, root)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = (binary, root);
        Ok(())
    }
}

#[cfg(windows)]
fn register_windows(binary: &str, exe: &Path, config: &Path) -> Result<Registered, i32> {
    let task_name = format!("{binary}-startup");
    let exe_s = exe.display().to_string();
    let arg = format!("ensure --config {}", config.display());
    // PowerShell single-quoted literals; double any embedded quote.
    let lit = |s: &str| format!("'{}'", s.replace('\'', "''"));
    let script = format!(
        "$a = New-ScheduledTaskAction -Execute {exe} -Argument {arg}; \
         $logon = New-ScheduledTaskTrigger -AtLogOn -User $env:USERNAME; \
         $repeat = New-ScheduledTaskTrigger -Once -At (Get-Date).AddMinutes(1) \
           -RepetitionInterval (New-TimeSpan -Minutes 5) \
           -RepetitionDuration (New-TimeSpan -Days 3650); \
         $settings = New-ScheduledTaskSettingsSet -MultipleInstances IgnoreNew \
           -ExecutionTimeLimit (New-TimeSpan -Minutes 10) -StartWhenAvailable \
           -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries; \
         Register-ScheduledTask -TaskName {name} -Action $a \
           -Trigger @($logon, $repeat) -Settings $settings -Force | Out-Null",
        exe = lit(&exe_s),
        arg = lit(&arg),
        name = lit(&task_name),
    );
    let status = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .status()
        .map_err(|_| 4)?;
    if status.success() {
        Ok(Registered::Done)
    } else {
        Err(4)
    }
}

#[cfg(windows)]
fn remove_windows(binary: &str, root: &Path) -> Result<(), i32> {
    let task_name = format!("{binary}-startup");
    let query = Command::new("schtasks")
        .args(["/query", "/tn", &task_name, "/fo", "list", "/v"])
        .output();
    let names_this_root = match query {
        Ok(out) => {
            let text = String::from_utf8_lossy(&out.stdout).into_owned()
                + &String::from_utf8_lossy(&out.stderr);
            text.contains(&root.display().to_string())
        }
        Err(_) => false,
    };
    if names_this_root {
        let status = Command::new("schtasks")
            .args(["/delete", "/tn", &task_name, "/f"])
            .status()
            .map_err(|_| 4)?;
        if !status.success() {
            return Err(4);
        }
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn units_dir() -> Option<std::path::PathBuf> {
    let home = std::env::var("HOME").ok()?;
    if home.is_empty() {
        return None;
    }
    Some(
        std::path::PathBuf::from(home)
            .join(".config")
            .join("systemd")
            .join("user"),
    )
}

#[cfg(target_os = "linux")]
fn systemctl(args: &[&str]) -> bool {
    Command::new("systemctl")
        .arg("--user")
        .args(args)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[cfg(target_os = "linux")]
fn register_linux(binary: &str, exe: &Path, config: &Path) -> Result<Registered, i32> {
    if !systemctl(&["show-environment"]) {
        return Ok(Registered::NoSession);
    }
    let Some(dir) = units_dir() else {
        return Ok(Registered::NoSession);
    };
    if std::fs::create_dir_all(&dir).is_err() {
        return Err(4);
    }
    let exec = format!("\"{}\" ensure --config \"{}\"", exe.display(), config.display());
    let startup = format!(
        "[Unit]\nDescription={binary} startup (ensure only)\n\n[Service]\nType=oneshot\nExecStart={exec}\n\n[Install]\nWantedBy=default.target\n"
    );
    let ensure_service = format!(
        "[Unit]\nDescription={binary} ensure\n\n[Service]\nType=oneshot\nExecStart={exec}\n"
    );
    let timer = format!(
        "[Unit]\nDescription={binary} five-minute ensure timer\n\n[Timer]\nOnUnitActiveSec=5min\nPersistent=true\nUnit={binary}-ensure.service\n\n[Install]\nWantedBy=timers.target\n"
    );
    let files = [
        (format!("{binary}-startup.service"), startup),
        (format!("{binary}-ensure.service"), ensure_service),
        (format!("{binary}-ensure.timer"), timer),
    ];
    for (name, content) in &files {
        if std::fs::write(dir.join(name), content).is_err() {
            return Err(4);
        }
    }
    if !systemctl(&["daemon-reload"]) {
        return Err(4);
    }
    let timer_unit = format!("{binary}-ensure.timer");
    if !systemctl(&["enable", "--now", &timer_unit]) {
        return Err(4);
    }
    let startup_unit = format!("{binary}-startup.service");
    if !systemctl(&["enable", &startup_unit]) {
        return Err(4);
    }
    Ok(Registered::Done)
}

#[cfg(target_os = "linux")]
fn remove_linux(binary: &str, root: &Path) -> Result<(), i32> {
    let Some(dir) = units_dir() else {
        return Ok(());
    };
    let config_probe = root.join("config.json").display().to_string();
    for name in [
        format!("{binary}-startup.service"),
        format!("{binary}-ensure.service"),
        format!("{binary}-ensure.timer"),
    ] {
        let path = dir.join(&name);
        let names_root = std::fs::read_to_string(&path)
            .map(|t| t.contains(&config_probe))
            .unwrap_or(false);
        if names_root {
            let _ = systemctl(&["disable", "--now", &name]);
            let _ = std::fs::remove_file(&path);
        }
    }
    if systemctl(&["show-environment"]) {
        let _ = systemctl(&["daemon-reload"]);
    }
    Ok(())
}
