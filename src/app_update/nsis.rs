//! Installing an update with the NSIS setup program.
//!
//! The verified setup program is written to the temporary folder, and the user has a few seconds to cancel. Then it is
//! started in passive mode (`/P`: a progress window, no questions) with `/R` (start Akhsia again when it is done), and
//! this copy quits so that the setup program can replace its files. The setup program closes a copy that is still
//! running (packaging/windows-installer.nsi).

use std::path::PathBuf;

use super::notices;
use super::package::InstallStep;

/// The arguments the setup program runs with: passive mode, and start the program again afterwards.
#[cfg_attr(not(windows), allow(dead_code))]
const SETUP_ARGUMENTS: [&str; 2] = ["/P", "/R"];

/// Writes the setup program to the temporary folder and counts down. Returns the step that runs it, or None when the
/// user cancelled.
pub(crate) fn prepare(version: &str, bytes: Vec<u8>, _steps: usize) -> Result<Option<InstallStep>, String> {
    let setup = std::env::temp_dir().join(format!("akhsia-{version}-setup.exe"));
    std::fs::write(&setup, &bytes).map_err(|error| format!("cannot save the setup program to {}: {error}", setup.display()))?;
    if !notices::wait_before_install(version) {
        let _ = std::fs::remove_file(&setup);
        return Ok(None);
    }
    Ok(Some(Box::new(move || run(setup))))
}

/// Starts the setup program, hidden behind PowerShell's Start-Process so that it is not tied to this process, and
/// quits.
#[cfg(windows)]
fn run(setup: PathBuf) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let powershell = std::env::var("SYSTEMROOT").map_or_else(
        |_| "powershell.exe".to_owned(),
        |root| format!("{root}\\System32\\WindowsPowerShell\\v1.0\\powershell.exe"),
    );
    let mut quoted = std::ffi::OsString::from("\"");
    quoted.push(&setup);
    quoted.push("\"");
    std::process::Command::new(powershell)
        .creation_flags(CREATE_NO_WINDOW)
        .args(["-NoProfile", "-WindowStyle", "Hidden", "Start-Process"])
        .arg(quoted)
        .arg("-ArgumentList")
        .arg(SETUP_ARGUMENTS.join(", "))
        .spawn()
        .map_err(|error| format!("the setup program could not be started: {error}"))?;
    log::info!("Started the setup program {}", setup.display());
    relm4::gtk::glib::MainContext::default().invoke(|| notices::quit_for_update(None));
    Ok(())
}

#[cfg(not(windows))]
fn run(setup: PathBuf) -> Result<(), String> {
    Err(format!("{} is a Windows setup program, and this is not Windows", setup.display()))
}
