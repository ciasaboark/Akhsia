use std::env;
use std::process::ExitCode;

#[path = "../build_support.rs"]
mod build_support;

/// Builds the compact About-window credits file used by packaged artifacts.
///
/// This binary remains available for packaging workflows that want to refresh
/// the generated credits file separately from a normal `cargo build`.
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Unable to generate about credits: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Generates credits and optionally runs the release build for packaging.
fn run() -> Result<(), String> {
    let build_release = env::args().skip(1).any(|arg| arg == "--build-release");

    build_support::generate_about_credits_json()?;

    if build_release {
        /*
         * Packaging workflows use this path after refreshing credits so the
         * build output stays aligned with the generated metadata.
         */
        let status = std::process::Command::new("cargo")
            .args(["build", "--release"])
            .status()
            .map_err(|error| format!("unable to run `cargo build --release`: {error}"))?;

        if !status.success() {
            return Err(format!(
                "`cargo build --release` failed with status {status}"
            ));
        }
    }

    Ok(())
}
