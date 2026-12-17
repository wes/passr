//! Check GitHub for a newer passr for Mac release.
//!
//! No API, no JSON: GitHub redirects `releases/latest` to the tag page of
//! whatever release is newest, so one HEAD request names it. curl does the
//! asking (macOS always has it), the same way everything else here shells
//! out. Failing — offline, rate-limited, no curl — just means no nudge.

use std::process::{Command, Stdio};

use crate::store;

/// The version this binary was built as.
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// The evergreen disk image: always the newest release.
pub const DOWNLOAD_URL: &str = "https://github.com/wes/passr/releases/latest/download/passr.dmg";

const LATEST_URL: &str = "https://github.com/wes/passr/releases/latest";

/// The newest released version, from where the "latest" redirect lands.
/// Blocks on the network; call it from the background executor.
pub fn latest_version() -> Option<String> {
    let out = Command::new("curl")
        .args([
            "-fsSIL",
            "--max-time",
            "10",
            "-o",
            "/dev/null",
            "-w",
            "%{url_effective}",
            LATEST_URL,
        ])
        .env("PATH", store::search_path())
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    version_from_redirect(&String::from_utf8_lossy(&out.stdout))
}

/// `…/releases/tag/desktop-v0.3.0` → `0.3.0`.
fn version_from_redirect(url: &str) -> Option<String> {
    let tag = url.trim().rsplit('/').next()?;
    let version = tag.strip_prefix("desktop-v")?;
    (!version.is_empty()).then(|| version.to_string())
}

/// True when `latest` is newer than `current`, numerically per segment, so
/// 0.10.0 beats 0.9.9.
pub fn is_newer(latest: &str, current: &str) -> bool {
    let parse = |s: &str| -> Vec<u64> {
        s.split('.')
            .map(|part| part.trim().parse().unwrap_or(0))
            .collect()
    };
    parse(latest) > parse(current)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_redirect() {
        assert_eq!(
            version_from_redirect("https://github.com/wes/passr/releases/tag/desktop-v0.3.0\n"),
            Some("0.3.0".to_string())
        );
        // Not a desktop tag, or no redirect happened: no version.
        assert_eq!(
            version_from_redirect("https://github.com/wes/passr/releases/tag/v1.2.3"),
            None
        );
        assert_eq!(
            version_from_redirect("https://github.com/wes/passr/releases/latest"),
            None
        );
        assert_eq!(version_from_redirect(""), None);
    }

    #[test]
    fn compares_versions_numerically() {
        assert!(is_newer("0.4.0", "0.3.0"));
        assert!(is_newer("0.10.0", "0.9.9"));
        assert!(is_newer("1.0.0", "0.99.99"));
        assert!(is_newer("0.3.1", "0.3.0"));
        assert!(!is_newer("0.3.0", "0.3.0"));
        assert!(!is_newer("0.2.9", "0.3.0"));
    }
}
