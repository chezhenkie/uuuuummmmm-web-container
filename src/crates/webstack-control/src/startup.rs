//! Ensure-only startup entries. Plain install registers entries that run
//! ensure only, never run directly: one Windows task per binary with
//! logon and five-minute repeat triggers, and on Linux a oneshot startup
//! unit plus a five-minute timer. With no systemd user session, install
//! writes no unit, warns, and still starts once. Entry names are global
//! per binary, so a second root install rewrites the entries.

use std::path::Path;
use std::process::Command;
use webstack_core::binary_file_name;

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

pub fn remove(binary: &str, root: &Path, config: &Path) -> Result<(), i32> {
    #[cfg(windows)]
    {
        remove_windows(binary, root, config)
    }
    #[cfg(target_os = "linux")]
    {
        remove_linux(binary, root, config)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = (binary, root, config);
        Ok(())
    }
}

/// Quote one argument using the Windows command-line rules so paths with
/// spaces, quotes or trailing backslashes survive CommandLineToArgvW.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn windows_quote_arg(arg: &str) -> String {
    if arg.is_empty() {
        return "\"\"".to_string();
    }
    let needs_quotes = arg
        .chars()
        .any(|c| c == ' ' || c == '\t' || c == '"' || c == '\n' || c == '\r');
    if !needs_quotes {
        return arg.to_string();
    }
    let mut out = String::with_capacity(arg.len() + 2);
    out.push('"');
    let mut backslashes = 0usize;
    for ch in arg.chars() {
        match ch {
            '\\' => backslashes += 1,
            '"' => {
                for _ in 0..(backslashes * 2 + 1) {
                    out.push('\\');
                }
                out.push('"');
                backslashes = 0;
            }
            other => {
                for _ in 0..backslashes {
                    out.push('\\');
                }
                out.push(other);
                backslashes = 0;
            }
        }
    }
    for _ in 0..(backslashes * 2) {
        out.push('\\');
    }
    out.push('"');
    out
}

#[cfg_attr(not(windows), allow(dead_code))]
fn windows_task_argument(config: &Path) -> String {
    format!(
        "ensure --config {}",
        windows_quote_arg(&config.display().to_string())
    )
}

#[cfg(windows)]
fn register_windows(binary: &str, exe: &Path, config: &Path) -> Result<Registered, i32> {
    let task_name = format!("{binary}-startup");
    let exe_s = exe.display().to_string();
    let arg = windows_task_argument(config);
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
fn remove_windows(binary: &str, root: &Path, config: &Path) -> Result<(), i32> {
    let task_name = format!("{binary}-startup");
    let exe = root.join(binary_file_name(binary));
    let exe_s = exe.display().to_string();
    let arg = windows_task_argument(config);
    let lit = |s: &str| format!("'{}'", s.replace('\'', "''"));
    let script = format!(
        "$t = $null; try {{ $t = Get-ScheduledTask -TaskName {name} -ErrorAction Stop }} \
         catch {{ if ($_.CategoryInfo.Category -ne 'ObjectNotFound') {{ throw }} }}; \
         if ($null -ne $t) {{ foreach ($a in $t.Actions) {{ \
           if ($a.Execute -eq {exe} -and $a.Arguments -eq {arg}) {{ Write-Output 'match' }} \
         }} }}; exit 0",
        name = lit(&task_name),
        exe = lit(&exe_s),
        arg = lit(&arg),
    );
    let out = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .output()
        .map_err(|_| 4)?;
    if !out.status.success() {
        return Err(4);
    }
    if String::from_utf8_lossy(&out.stdout).contains("match") {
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

/// Quote one argument per systemd unit and ExecStart parsing rules:
/// double quotes protect whitespace, backslash escapes backslash and
/// double quote, and percent and dollar are doubled against specifier
/// and environment expansion.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn systemd_escape_arg(arg: &str) -> String {
    let mut out = String::with_capacity(arg.len() + 2);
    out.push('"');
    for ch in arg.chars() {
        match ch {
            '%' => out.push_str("%%"),
            '$' => out.push_str("$$"),
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn systemd_command_line(exe: &Path, config: &Path) -> String {
    format!(
        "{} ensure --config {}",
        systemd_escape_arg(&exe.display().to_string()),
        systemd_escape_arg(&config.display().to_string())
    )
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn systemd_exec_start(exe: &Path, config: &Path) -> String {
    format!("ExecStart={}", systemd_command_line(exe, config))
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn unit_has_exec_start(text: &str, expected: &str) -> bool {
    text.lines().any(|line| line.trim_end() == expected)
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn matching_unit_files(
    dir: &Path,
    binary: &str,
    root: &Path,
    config: &Path,
) -> Option<[String; 3]> {
    let exe = root.join(binary_file_name(binary));
    let expected = systemd_exec_start(&exe, config);
    let names = [
        format!("{binary}-startup.service"),
        format!("{binary}-ensure.service"),
        format!("{binary}-ensure.timer"),
    ];
    let names_root = [&names[0], &names[1]].iter().any(|name| {
        std::fs::read_to_string(dir.join(name))
            .map(|text| unit_has_exec_start(&text, &expected))
            .unwrap_or(false)
    });
    if names_root {
        Some(names)
    } else {
        None
    }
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
    let exec = systemd_command_line(exe, config);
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
fn remove_linux(binary: &str, root: &Path, config: &Path) -> Result<(), i32> {
    let Some(dir) = units_dir() else {
        return Ok(());
    };
    if let Some(names) = matching_unit_files(&dir, binary, root, config) {
        for name in &names {
            let _ = systemctl(&["disable", "--now", name]);
            let _ = std::fs::remove_file(dir.join(name));
        }
    }
    if systemctl(&["show-environment"]) {
        let _ = systemctl(&["daemon-reload"]);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn windows_quote_arg_preserves_paths_and_escapes_specials() {
        assert_eq!(
            windows_quote_arg("C:\\webmoat\\config.json"),
            "C:\\webmoat\\config.json"
        );
        assert_eq!(
            windows_quote_arg("C:\\Program Files\\webmoat\\config.json"),
            "\"C:\\Program Files\\webmoat\\config.json\""
        );
        assert_eq!(
            windows_quote_arg("C:\\Program Files\\dir\\"),
            "\"C:\\Program Files\\dir\\\\\""
        );
        assert_eq!(windows_quote_arg("a\"b"), "\"a\\\"b\"");
        assert_eq!(windows_quote_arg(""), "\"\"");
        let arg = windows_task_argument(&PathBuf::from("C:\\Program Files\\a.json"));
        assert_eq!(
            arg,
            "ensure --config \"C:\\Program Files\\a.json\""
        );
    }

    #[test]
    fn systemd_escape_handles_specifiers_quotes_backslashes_and_dollar() {
        let escaped = systemd_escape_arg("/srv/a b/%node/\"q\"\\back$");
        assert_eq!(escaped, "\"/srv/a b/%%node/\\\"q\\\"\\\\back$$\"");
        assert!(systemd_escape_arg("/srv/plain").starts_with('"'));
    }

    #[test]
    fn unit_match_requires_exact_root_and_config_path() {
        let root = Path::new("/srv/webmoat");
        let config = root.join("custom.json");
        let exe = root.join("webmoat");
        let expected = systemd_exec_start(&exe, &config);
        let unit = format!(
            "[Unit]\nDescription=webmoat\n\n[Service]\nType=oneshot\n{}\n",
            expected
        );
        assert!(unit_has_exec_start(&unit, &expected));
        let sibling_exe = Path::new("/srv/webmoat2").join("webmoat");
        let sibling = systemd_exec_start(&sibling_exe, &config);
        assert!(!unit_has_exec_start(&unit, &sibling));
        let other_config = systemd_exec_start(&exe, &root.join("config.json"));
        assert!(!unit_has_exec_start(&unit, &other_config));
    }

    #[test]
    fn matching_unit_files_requires_exact_root_and_config_includes_timer() {
        let dir = std::env::temp_dir().join(format!(
            "webstack-startup-units-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let root = Path::new("/srv/webmoat");
        let config = root.join("custom.json");
        let exe = root.join(binary_file_name("webmoat"));
        let exec = systemd_command_line(&exe, &config);
        for name in ["webmoat-startup.service", "webmoat-ensure.service"] {
            let text = format!("[Service]\nType=oneshot\nExecStart={exec}\n");
            std::fs::write(dir.join(name), text).unwrap();
        }
        let matched = matching_unit_files(&dir, "webmoat", root, &config).unwrap();
        assert_eq!(matched[2], "webmoat-ensure.timer");
        assert!(matching_unit_files(
            &dir,
            "webmoat",
            Path::new("/srv/webmoat2"),
            &config
        )
        .is_none());
        assert!(matching_unit_files(
            &dir,
            "webmoat",
            root,
            &root.join("config.json")
        )
        .is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
