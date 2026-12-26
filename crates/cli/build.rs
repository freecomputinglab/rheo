//! With feature `bundled-tinymist`, gzips the tinymist executable named by
//! `RHEO_BUNDLED_TINYMIST` into `OUT_DIR/tinymist.gz` for `include_bytes!`,
//! and exports its version and a short hash of its bytes to the crate.
//!
//! This script never touches the network: whoever builds with the feature
//! (the release workflow) downloads and verifies the binary first.

const BINARY_ENV: &str = "RHEO_BUNDLED_TINYMIST";
const VERSION_ENV: &str = "RHEO_BUNDLED_TINYMIST_VERSION";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed={BINARY_ENV}");
    println!("cargo:rerun-if-env-changed={VERSION_ENV}");
    #[cfg(feature = "bundled-tinymist")]
    bundled::embed();
}

#[cfg(feature = "bundled-tinymist")]
mod bundled {
    use super::{BINARY_ENV, VERSION_ENV};
    use flate2::Compression;
    use flate2::write::GzEncoder;
    use std::io::Write;
    use std::path::{Path, PathBuf};

    pub fn embed() {
        let source = std::env::var_os(BINARY_ENV).unwrap_or_else(|| {
            panic!(
                "feature `bundled-tinymist` needs {BINARY_ENV} set to the path of a tinymist \
                 executable to embed"
            )
        });
        let source = PathBuf::from(source);
        println!("cargo:rerun-if-changed={}", source.display());
        let version = std::env::var(VERSION_ENV).unwrap_or_else(|_| {
            panic!(
                "feature `bundled-tinymist` needs {VERSION_ENV} set to the version of the \
                 tinymist in {BINARY_ENV} (e.g. 0.15.14)"
            )
        });
        let bytes = std::fs::read(&source).unwrap_or_else(|err| {
            panic!(
                "{BINARY_ENV} names {}, which could not be read: {err}",
                source.display()
            )
        });
        let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
        write_gz(&out_dir.join("tinymist.gz"), &bytes);
        println!("cargo:rustc-env={VERSION_ENV}={version}");
        println!(
            "cargo:rustc-env=RHEO_BUNDLED_TINYMIST_HASH={:012x}",
            fnv1a(&bytes) >> 16
        );
    }

    fn write_gz(dest: &Path, bytes: &[u8]) {
        let file = std::fs::File::create(dest)
            .unwrap_or_else(|err| panic!("creating {}: {err}", dest.display()));
        let mut encoder = GzEncoder::new(file, Compression::default());
        encoder
            .write_all(bytes)
            .and_then(|()| encoder.finish().map(drop))
            .unwrap_or_else(|err| panic!("writing {}: {err}", dest.display()));
    }

    /// 64-bit FNV-1a: deterministic across toolchains, unlike `DefaultHasher`,
    /// and enough to tell two embedded tinymists apart in the cache path.
    fn fnv1a(bytes: &[u8]) -> u64 {
        bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
        })
    }
}
