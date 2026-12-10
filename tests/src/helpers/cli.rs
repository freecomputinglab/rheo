use std::process::Command;

/// Build a `Command` that invokes the rheo CLI.
///
/// - If `RHEO_BIN` is set: returns `Command::new(<RHEO_BIN>)` — caller appends
///   subcommand args directly (no `cargo run` prefix).
/// - Else: returns `Command::new("cargo")` with `run` + optional
///   `--manifest-path <manifest>` + `-p rheo --`, where `<manifest>` is
///   `RHEO_MANIFEST` if set, else rheo's root `Cargo.toml` (`../Cargo.toml`).
pub fn rheo_cli_command() -> Command {
    if let Ok(bin) = std::env::var("RHEO_BIN") {
        Command::new(bin)
    } else {
        let mut cmd = Command::new("cargo");
        cmd.arg("run");
        let manifest = std::env::var("RHEO_MANIFEST")
            .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../Cargo.toml").to_string());
        cmd.args(["--manifest-path", &manifest]);
        cmd.args(["-p", "rheo", "--"]);
        cmd
    }
}
