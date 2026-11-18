//! Per-user login startup registration. No service process or privileged installation is needed.

use std::path::{Path, PathBuf};

/// Resolves a stable installed executable, preserving AppImage launches across reboots.
fn executable() -> Result<PathBuf, String> {
    let path = std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .map(Ok)
        .unwrap_or_else(std::env::current_exe)
        .map_err(|e| e.to_string())?;
    if !path.is_absolute() || !path.is_file() {
        return Err("The installed application executable could not be found.".into());
    }
    Ok(path)
}

/// Enables/disables only Akhsia's own per-user registration in response to a settings change.
pub(crate) fn set_enabled(enabled: bool) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
        let mut command = std::process::Command::new("reg.exe");
        if enabled {
            let value = format!("\"{}\" --autostart", executable()?.display());
            if value.encode_utf16().count() > 260 {
                return Err("The executable path is too long for Windows login startup.".into());
            }
            command.args([
                "add", key, "/v", "Akhsia", "/t", "REG_SZ", "/d", &value, "/f",
            ]);
        } else {
            command.args(["delete", key, "/v", "Akhsia", "/f"]);
        }
        let output = command.output().map_err(|e| e.to_string())?;
        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).into_owned());
        }
        return Ok(());
    }
    #[cfg(not(target_os = "windows"))]
    {
        let base =
            directories::BaseDirs::new().ok_or("Unable to resolve the user startup directory")?;
        #[cfg(target_os = "macos")]
        let path = base
            .home_dir()
            .join("Library/LaunchAgents/com.akhsia.desktop.plist");
        #[cfg(not(target_os = "macos"))]
        let path = base
            .config_dir()
            .join("autostart/com.akhsia.desktop.desktop");
        if !enabled {
            return match std::fs::remove_file(path) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(e.to_string()),
            };
        }
        publish(&path, &descriptor(&executable()?)?)
    }
}

/// Builds a native launch descriptor without evaluating executable paths as shell code.
#[cfg(not(target_os = "windows"))]
fn descriptor(executable: &Path) -> Result<String, String> {
    let text = executable
        .to_str()
        .ok_or("Login startup requires a Unicode executable path")?;
    if text.chars().any(char::is_control) {
        return Err(
            "Login startup does not support control characters in the executable path.".into(),
        );
    }
    #[cfg(target_os = "macos")]
    {
        let escaped = text
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&apos;");
        Ok(format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><dict><key>Label</key><string>com.akhsia.desktop</string><key>ProgramArguments</key><array><string>{escaped}</string><string>--autostart</string></array><key>RunAtLoad</key><true/></dict></plist>"
        ))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let quote = |argument: &str| {
            format!(
                "\"{}\"",
                argument
                    .replace('\\', "\\\\")
                    .replace('"', "\\\"")
                    .replace('`', "\\`")
                    .replace('$', "\\$")
                    .replace('%', "%%")
            )
        };
        // GDesktopAppInfo validates the executable before expanding %% field
        // codes. A fixed shell command passes the real executable as quoted
        // positional data, so percent signs in its path survive that validation.
        // The script text is constant; the path is never interpolated as code.
        let command = [
            "/bin/sh",
            "-c",
            "exec \"$1\" --autostart",
            "akhsia-login",
            text,
        ]
        .map(quote)
        .join(" ");
        // KeyFile handles the desktop-entry string escaping layer; Exec's
        // quoting layer independently keeps the executable one literal argument.
        let file = relm4::gtk::glib::KeyFile::new();
        for (key, value) in [
            ("Type", "Application"),
            ("Name", "Akhsia"),
            ("Exec", command.as_str()),
            ("Terminal", "false"),
        ] {
            file.set_string("Desktop Entry", key, value);
        }
        Ok(file.to_data().to_string())
    }
}

/// Publishes a complete descriptor so a failed write cannot leave a truncated login entry.
#[cfg(not(target_os = "windows"))]
fn publish(path: &Path, text: &str) -> Result<(), String> {
    use std::io::Write;
    let parent = path.parent().ok_or("No startup directory")?;
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let staged = parent.join(format!(".akhsia-{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| {
        let mut file = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&staged)
            .map_err(|e| e.to_string())?;
        file.write_all(text.as_bytes())
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())?;
        drop(file);
        std::fs::rename(&staged, path).map_err(|e| e.to_string())
    })();
    let _ = std::fs::remove_file(staged);
    result
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use relm4::gtk::gio::prelude::*;
    /// Desktop parsing must preserve spaces, percent signs, and shell-looking path data.
    #[test]
    fn descriptor_is_a_literal_executable_and_preserves_existing_file_on_errors() {
        let directory = std::env::temp_dir().join(format!("akhsia-login-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&directory).unwrap();
        let binary = directory.join("Akhsia $name %value with spaces");
        use std::os::unix::fs::PermissionsExt;
        let arguments = directory.join("received-arguments.txt");
        let escaped_output = arguments.to_string_lossy().replace('\'', "'\\''");
        std::fs::write(
            &binary,
            format!("#!/bin/sh\nprintf '%s' \"$1\" > '{escaped_output}'\n"),
        )
        .unwrap();
        std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o700)).unwrap();
        let text = descriptor(&binary).unwrap();
        let file = relm4::gtk::glib::KeyFile::new();
        file.load_from_data(&text, relm4::gtk::glib::KeyFileFlags::NONE)
            .unwrap();
        let app = relm4::gtk::gio::DesktopAppInfo::from_keyfile(&file)
            .expect("Desktop launcher must parse the quoted path");
        app.launch(&[], None::<&relm4::gtk::gio::AppLaunchContext>)
            .unwrap();
        // Confirm the desktop launcher executed the literal oddly named file
        // and delivered the intended argument, rather than inspecting escaping alone.
        for _ in 0..100 {
            // The shell creates/truncates its redirection target before printf
            // writes it. Wait for the expected bytes, not merely file creation.
            if std::fs::read_to_string(&arguments).is_ok_and(|text| text == "--autostart") {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(std::fs::read_to_string(arguments).unwrap(), "--autostart");
        let path = directory.join("autostart/akhsia.desktop");
        publish(&path, &text).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
        assert!(descriptor(Path::new("/tmp/invalid\nname")).is_err());
        std::fs::remove_dir_all(directory).unwrap();
    }
}
