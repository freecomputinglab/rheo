//! Conversion between filesystem paths and percent-encoded `file://` URIs.

use std::path::{Path, PathBuf};

pub(crate) struct FileUri;

impl FileUri {
    /// The `file://` URI of `path`, percent-encoding every byte outside
    /// `A-Za-z0-9-._~/`.
    pub(crate) fn from_path(path: &Path) -> String {
        let mut uri = String::from("file://");
        for &b in path.as_os_str().as_encoded_bytes() {
            if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) {
                uri.push(b as char);
            } else {
                uri.push_str(&format!("%{b:02X}"));
            }
        }
        uri
    }

    /// The filesystem path of a `file://` URI, percent-decoded.
    pub(crate) fn to_path(uri: &str) -> Option<PathBuf> {
        let rest = uri.strip_prefix("file://")?;
        let mut bytes = Vec::with_capacity(rest.len());
        let mut it = rest.bytes();
        while let Some(b) = it.next() {
            if b == b'%' {
                let hi = (it.next()? as char).to_digit(16)?;
                let lo = (it.next()? as char).to_digit(16)?;
                bytes.push((hi * 16 + lo) as u8);
            } else {
                bytes.push(b);
            }
        }
        Some(PathBuf::from(String::from_utf8(bytes).ok()?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_spaces_and_unicode() {
        assert_eq!(
            FileUri::from_path(Path::new("/a b/é#.typ")),
            "file:///a%20b/%C3%A9%23.typ"
        );
    }

    #[test]
    fn round_trips() {
        let p = Path::new("/a b/é#.typ");
        assert_eq!(
            FileUri::to_path(&FileUri::from_path(p)),
            Some(p.to_path_buf())
        );
    }
}
