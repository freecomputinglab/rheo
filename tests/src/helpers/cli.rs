use std::path::PathBuf;
use std::process::Command;
use std::sync::OnceLock;

static BUILT_BIN: OnceLock<PathBuf> = OnceLock::new();

/// Build a `Command` that invokes the rheo CLI; callers append subcommand args.
///
/// - If `RHEO_BIN` is set: `Command::new(<RHEO_BIN>)`.
/// - Else: builds rheo once per test process with `cargo build -p rheo` against
///   `RHEO_MANIFEST` (default rheo's root `Cargo.toml`, `../Cargo.toml`), then
///   returns `Command::new(<built binary>)`. Building once keeps cargo lock
///   waits out of per-test timeouts.
pub fn rheo_cli_command() -> Command {
    match std::env::var("RHEO_BIN") {
        Ok(bin) => Command::new(bin),
        Err(_) => Command::new(BUILT_BIN.get_or_init(build_rheo)),
    }
}

fn build_rheo() -> PathBuf {
    let manifest = std::env::var("RHEO_MANIFEST")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../Cargo.toml").to_string());
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());

    let build = Command::new(&cargo)
        .args(["build", "-p", "rheo", "--manifest-path", &manifest])
        .output()
        .expect("failed to run cargo build");
    assert!(
        build.status.success(),
        "cargo build -p rheo failed:\n{}",
        String::from_utf8_lossy(&build.stderr)
    );

    let meta = Command::new(&cargo)
        .args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--manifest-path",
            &manifest,
        ])
        .output()
        .expect("failed to run cargo metadata");
    assert!(
        meta.status.success(),
        "cargo metadata failed:\n{}",
        String::from_utf8_lossy(&meta.stderr)
    );
    let meta: serde_json::Value =
        serde_json::from_slice(&meta.stdout).expect("cargo metadata emitted invalid JSON");
    let target_dir = meta["target_directory"]
        .as_str()
        .expect("cargo metadata has no target_directory");
    PathBuf::from(target_dir)
        .join("debug")
        .join(format!("rheo{}", std::env::consts::EXE_SUFFIX))
}
