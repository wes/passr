//! Thin adapter over the `pass` CLI. A port of `src/pass.ts` from the TUI.
//!
//! Every read and every mutation shells out to `pass`. passr never touches gpg
//! directly and never writes into the store itself. The one exception is
//! enumerating entry names, which walks the store directory for `*.gpg` files
//! (exactly what `pass ls` does internally, minus the ASCII tree).
//!
//! Everything here blocks. The UI calls it from the background executor.

use std::cmp::Ordering;
use std::ffi::OsString;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::SystemTime;

use anyhow::{Result, anyhow, bail};
use zeroize::Zeroizing;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Store-relative name, e.g. "github/personal". The id `pass` uses.
    pub path: String,
    /// Last path segment, e.g. "personal".
    pub name: String,
    /// Parent folder, e.g. "github". Empty for top-level entries.
    pub folder: String,
    pub modified: SystemTime,
    pub size: u64,
}

impl Entry {
    fn from_path(path: String, modified: SystemTime, size: u64) -> Self {
        let (folder, name) = match path.rfind('/') {
            Some(i) => (path[..i].to_string(), path[i + 1..].to_string()),
            None => (String::new(), path.clone()),
        };
        Self {
            path,
            name,
            folder,
            modified,
            size,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Store {
    root: PathBuf,
}

impl Store {
    /// The store `pass` would use, honouring PASSWORD_STORE_DIR.
    pub fn from_env() -> Self {
        let root = std::env::var_os("PASSWORD_STORE_DIR")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| home_dir().join(".password-store"));
        Self { root }
    }

    #[cfg(test)]
    pub fn at(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// `~/.password-store` rather than `/Users/you/.password-store`.
    pub fn pretty_root(&self) -> String {
        let home = home_dir();
        match self.root.strip_prefix(&home) {
            Ok(rest) => format!("~/{}", rest.display()),
            Err(_) => self.root.display().to_string(),
        }
    }

    pub fn is_initialised(&self) -> bool {
        self.root.join(".gpg-id").is_file()
    }

    pub fn is_git(&self) -> bool {
        self.root.join(".git").join("HEAD").is_file()
    }

    /// Every entry in the store, sorted by name.
    pub fn list(&self) -> Result<Vec<Entry>> {
        let mut out = Vec::new();
        walk(&self.root, &self.root, &mut out);
        out.sort_by(compare_entries);
        Ok(out)
    }

    /// Decrypt an entry if gpg-agent can do it without asking. Nothing is ever
    /// shown to the user: a desktop app has no terminal to lend a
    /// `pinentry-curses`, so when a passphrase is needed we say so and the
    /// app asks for it itself (see [`Store::show_with_passphrase`]).
    pub fn show(&self, path: &str) -> Result<Decrypted> {
        let probe = self.run(&["show", path], None, Some("--pinentry-mode error"))?;
        if probe.ok {
            return Ok(Decrypted::Text(probe.stdout));
        }
        if needs_passphrase(&probe.stderr) {
            return Ok(Decrypted::NeedsPassphrase);
        }
        bail!(
            "{}",
            first_line(&probe.stderr).unwrap_or("gpg could not decrypt this entry")
        )
    }

    /// Decrypt an entry with the passphrase the user typed.
    ///
    /// gpg's loopback mode takes the passphrase on stdin instead of asking
    /// gpg-agent's pinentry. The agent still checks it and caches it as usual,
    /// so later entries decrypt without asking again until its cache expires.
    pub fn show_with_passphrase(&self, path: &str, passphrase: &str) -> Result<String> {
        let mut input = Zeroizing::new(String::with_capacity(passphrase.len() + 1));
        input.push_str(passphrase);
        input.push('\n');
        let out = self.run(
            &["show", path],
            Some(&input),
            Some("--batch --pinentry-mode loopback --passphrase-fd 0"),
        )?;
        if out.ok {
            return Ok(out.stdout);
        }
        let stderr = out.stderr.to_lowercase();
        if stderr.contains("bad passphrase") || stderr.contains("no passphrase given") {
            return Err(BadPassphrase.into());
        }
        if stderr.contains("forbidden") || stderr.contains("not supported") {
            bail!(
                "gpg-agent won't accept a passphrase from passr (no-allow-loopback-pinentry \
                 is set). Remove that from ~/.gnupg/gpg-agent.conf, or install pinentry-mac."
            );
        }
        bail!(
            "{}",
            first_line(&out.stderr).unwrap_or("gpg could not decrypt this entry")
        )
    }

    /// Create or overwrite an entry.
    pub fn write(&self, path: &str, content: &str) -> Result<()> {
        let mut body = content.to_string();
        if !body.ends_with('\n') {
            body.push('\n');
        }
        self.run_ok(&["insert", "-m", "-f", path], Some(&body))
    }

    pub fn remove(&self, path: &str) -> Result<()> {
        self.run_ok(&["rm", "-f", path], None)
    }

    pub fn rename(&self, from: &str, to: &str) -> Result<()> {
        self.run_ok(&["mv", "-f", from, to], None)
    }

    fn run_ok(&self, args: &[&str], stdin: Option<&str>) -> Result<()> {
        let out = self.run(args, stdin, None)?;
        if out.ok {
            Ok(())
        } else {
            let detail = first_line(&out.stderr)
                .or_else(|| first_line(&out.stdout))
                .unwrap_or("pass failed");
            Err(anyhow!(detail.to_string()))
        }
    }

    fn run(&self, args: &[&str], stdin: Option<&str>, gpg_opts: Option<&str>) -> Result<Output> {
        let mut cmd = Command::new("pass");
        cmd.args(args)
            .env("PATH", search_path())
            .env("PASSWORD_STORE_DIR", &self.root)
            // pass colours `generate` output and some errors when it thinks
            // it has a terminal; it doesn't, but be explicit.
            .env("TERM", "dumb")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .stdin(if stdin.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            });
        if let Some(extra) = gpg_opts {
            let existing = std::env::var("PASSWORD_STORE_GPG_OPTS").unwrap_or_default();
            cmd.env(
                "PASSWORD_STORE_GPG_OPTS",
                format!("{existing} {extra}").trim(),
            );
        }

        let mut child = cmd.spawn().map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                anyhow!("`pass` isn't installed, or isn't on PATH")
            } else {
                anyhow!("couldn't run pass: {e}")
            }
        })?;

        if let Some(input) = stdin
            && let Some(mut pipe) = child.stdin.take()
        {
            // pass may exit before reading everything (a bad path, say); a
            // broken pipe here is reported through the exit status instead.
            let _ = pipe.write_all(input.as_bytes());
        }

        let out = child.wait_with_output()?;
        Ok(Output {
            ok: out.status.success(),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: strip_ansi(&String::from_utf8_lossy(&out.stderr)),
        })
    }
}

/// Where the store stands relative to its git upstream.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GitStatus {
    /// Local commits the upstream doesn't have.
    pub ahead: usize,
    /// Upstream commits we don't have, as of the last fetch.
    pub behind: usize,
    /// Uncommitted changes — unusual, since pass commits every write.
    pub dirty: bool,
    /// False when the branch has no upstream to compare against.
    pub has_upstream: bool,
}

/// What a sync did.
#[derive(Clone, Copy, Debug)]
pub struct SyncOutcome {
    pub pulled: usize,
    pub pushed: usize,
}

impl Store {
    /// Run git in the store, as `pass git` would. Never prompts for
    /// credentials: with no terminal to ask on, failing beats hanging.
    fn git(&self, args: &[&str]) -> Result<Output> {
        let out = Command::new("git")
            .arg("-C")
            .arg(&self.root)
            .args(args)
            .env("PATH", search_path())
            .env("TERM", "dumb")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_OPTIONAL_LOCKS", "0")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(|e| {
                if e.kind() == std::io::ErrorKind::NotFound {
                    anyhow!("`git` isn't installed, or isn't on PATH")
                } else {
                    anyhow!("couldn't run git: {e}")
                }
            })?;
        Ok(Output {
            ok: out.status.success(),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: strip_ansi(&String::from_utf8_lossy(&out.stderr)),
        })
    }

    fn git_ok(&self, args: &[&str]) -> Result<String> {
        let out = self.git(args)?;
        if out.ok {
            Ok(out.stdout)
        } else {
            let detail = first_line(&out.stderr)
                .or_else(|| first_line(&out.stdout))
                .unwrap_or("git failed");
            Err(anyhow!(detail.to_string()))
        }
    }

    /// Download what the remote has, so [`Store::git_status`] is current.
    /// Needs the network; callers treat failure as "status may be stale".
    pub fn git_fetch(&self) -> Result<()> {
        self.git_ok(&["fetch", "--quiet"]).map(|_| ())
    }

    /// Where the store stands against its upstream, without touching the
    /// network: `behind` counts what the last fetch saw.
    pub fn git_status(&self) -> Result<GitStatus> {
        let dirty = !self.git_ok(&["status", "--porcelain"])?.trim().is_empty();
        let counts = self.git(&["rev-list", "--count", "--left-right", "HEAD...@{upstream}"])?;
        if !counts.ok {
            // No upstream (or an unborn branch): nothing to compare against.
            return Ok(GitStatus {
                dirty,
                ..Default::default()
            });
        }
        let (ahead, behind) = parse_ahead_behind(&counts.stdout);
        Ok(GitStatus {
            ahead,
            behind,
            dirty,
            has_upstream: true,
        })
    }

    /// Fetch, rebase onto the upstream if it moved, then push what's local.
    pub fn git_sync(&self) -> Result<SyncOutcome> {
        self.git_ok(&["fetch", "--quiet"])?;
        let before = self.git_status()?;
        if !before.has_upstream {
            bail!(
                "This branch has no upstream. Run `pass git push -u origin HEAD` once, \
                 then passr can sync."
            );
        }
        if before.behind > 0 {
            self.git_ok(&["pull", "--rebase", "--autostash", "--quiet"])?;
        }
        // A rebase rewrites local commits, so count again before pushing.
        let after = self.git_status()?;
        if after.ahead > 0 {
            self.git_ok(&["push", "--quiet"])?;
        }
        Ok(SyncOutcome {
            pulled: before.behind,
            pushed: after.ahead,
        })
    }
}

/// `git rev-list --count --left-right HEAD...@{upstream}` prints "A\tB".
fn parse_ahead_behind(s: &str) -> (usize, usize) {
    let mut parts = s.split_whitespace();
    let ahead = parts.next().and_then(|n| n.parse().ok()).unwrap_or(0);
    let behind = parts.next().and_then(|n| n.parse().ok()).unwrap_or(0);
    (ahead, behind)
}

/// Ask gpg-agent to forget every cached passphrase, so the next decrypt
/// prompts. This is what makes Lock a lock rather than a privacy screen.
pub fn forget_agent_passphrases() {
    let _ = Command::new("gpg-connect-agent")
        .args(["reloadagent", "/bye"])
        .env("PATH", search_path())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// True when the `pass` binary can be found.
pub fn pass_available() -> bool {
    std::env::split_paths(&search_path()).any(|dir| dir.join("pass").is_file())
}

/// The result of decrypting without prompting.
pub enum Decrypted {
    Text(String),
    /// gpg-agent doesn't have the passphrase; it has to be asked for.
    NeedsPassphrase,
}

/// The passphrase was wrong (or empty).
#[derive(Debug)]
pub struct BadPassphrase;

impl std::fmt::Display for BadPassphrase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("That passphrase isn't right")
    }
}

impl std::error::Error for BadPassphrase {}

struct Output {
    ok: bool,
    stdout: String,
    stderr: String,
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<Entry>) {
    let Ok(items) = std::fs::read_dir(dir) else {
        return;
    };
    for item in items.flatten() {
        let name = item.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') {
            continue;
        }
        let Ok(kind) = item.file_type() else { continue };
        let full = item.path();
        if kind.is_dir() {
            walk(root, &full, out);
        } else if kind.is_file() && name.ends_with(".gpg") {
            let Ok(rel) = full.strip_prefix(root) else {
                continue;
            };
            let rel = rel
                .components()
                .map(|c| c.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/");
            let rel = rel.trim_end_matches(".gpg").to_string();
            let meta = item.metadata().ok();
            let modified = meta
                .as_ref()
                .and_then(|m| m.modified().ok())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            let size = meta.map(|m| m.len()).unwrap_or(0);
            out.push(Entry::from_path(rel, modified, size));
        }
    }
}

/// Order by the full path — folder then leaf name — ignoring case, matching
/// the folder/name rows the list draws.
pub fn compare_entries(a: &Entry, b: &Entry) -> Ordering {
    natural_lower(&a.path)
        .cmp(&natural_lower(&b.path))
        .then_with(|| a.path.cmp(&b.path))
}

fn natural_lower(s: &str) -> String {
    s.to_lowercase()
}

/// gpg couldn't get a passphrase non-interactively, so it's worth asking.
fn needs_passphrase(stderr: &str) -> bool {
    let s = stderr.to_lowercase();
    [
        "no pinentry",
        "inappropriate ioctl",
        "no such file or directory",
        "no secret key",
        "cancel",
        "timeout",
        "bad passphrase",
        "problem with the agent",
    ]
    .iter()
    .any(|needle| s.contains(needle))
}

fn first_line(s: &str) -> Option<&str> {
    s.lines().map(str::trim).find(|l| !l.is_empty())
}

pub fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' && chars.peek() == Some(&'[') {
            chars.next();
            for c in chars.by_ref() {
                if c.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

pub fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

/// PATH for child processes.
///
/// An app opened from Finder or a desktop launcher inherits a bare PATH
/// (/usr/bin:/bin:…), which finds neither a Homebrew `pass` nor the GNU getopt
/// and gpg it needs. Put the usual package-manager locations in front.
pub fn search_path() -> OsString {
    let home = home_dir();
    let mut dirs: Vec<PathBuf> = vec![
        PathBuf::from("/opt/homebrew/bin"),
        PathBuf::from("/usr/local/bin"),
        PathBuf::from("/opt/local/bin"),
        home.join(".nix-profile/bin"),
        PathBuf::from("/run/current-system/sw/bin"),
        PathBuf::from("/nix/var/nix/profiles/default/bin"),
        home.join(".local/bin"),
    ];
    if let Some(existing) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&existing) {
            if !dirs.contains(&dir) {
                dirs.push(dir);
            }
        }
    }
    for dir in ["/usr/bin", "/bin", "/usr/sbin", "/sbin"] {
        let dir = PathBuf::from(dir);
        if !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    std::env::join_paths(dirs).unwrap_or_default()
}

/// Validate a name typed for a new or renamed entry.
pub fn validate_entry_name(name: &str) -> Option<&'static str> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Some("Name can't be empty");
    }
    if trimmed.starts_with('/') || trimmed.starts_with('~') {
        return Some("Name must be relative to the store");
    }
    if trimmed.ends_with('/') {
        return Some("Name can't end with /");
    }
    if trimmed.contains("//") {
        return Some("Name can't contain //");
    }
    if trimmed.split('/').any(|seg| seg == "." || seg == "..") {
        return Some("Name can't contain . or .. segments");
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return Some("Name contains control characters");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entry_splits_folder_and_name() {
        let e = Entry::from_path("a/b/c".into(), SystemTime::UNIX_EPOCH, 0);
        assert_eq!(e.folder, "a/b");
        assert_eq!(e.name, "c");
        let e = Entry::from_path("top".into(), SystemTime::UNIX_EPOCH, 0);
        assert_eq!(e.folder, "");
        assert_eq!(e.name, "top");
    }

    #[test]
    fn walks_store_and_skips_dotfiles() {
        let dir = std::env::temp_dir().join(format!("passr-walk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("web/sub")).unwrap();
        std::fs::create_dir_all(dir.join(".git")).unwrap();
        for f in [
            "web/github.gpg",
            "web/sub/deep.gpg",
            "email.gpg",
            ".git/x.gpg",
            "notes.txt",
        ] {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        let store = Store::at(&dir);
        let paths: Vec<_> = store.list().unwrap().into_iter().map(|e| e.path).collect();
        assert_eq!(paths, vec!["email", "web/github", "web/sub/deep"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn validates_names() {
        assert!(validate_entry_name("").is_some());
        assert!(validate_entry_name("/abs").is_some());
        assert!(validate_entry_name("a/../b").is_some());
        assert!(validate_entry_name("a//b").is_some());
        assert!(validate_entry_name("dir/").is_some());
        assert!(validate_entry_name("web/github").is_none());
        assert!(validate_entry_name("a.b/c..d").is_none());
    }

    #[test]
    fn git_status_and_sync_round_trip() {
        let base = std::env::temp_dir().join(format!("passr-git-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let remote = base.join("remote.git");
        let a = base.join("a");
        let b = base.join("b");
        std::fs::create_dir_all(&remote).unwrap();

        let git = |dir: &Path, args: &[&str]| {
            let out = Command::new("git")
                .arg("-C")
                .arg(dir)
                .args(args)
                .env("GIT_TERMINAL_PROMPT", "0")
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "git {args:?} failed: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        };
        // Local config, so the machine's global config (a signing key, say)
        // can't leak into the test.
        let configure = |dir: &Path| {
            git(dir, &["config", "user.name", "passr test"]);
            git(dir, &["config", "user.email", "test@passr.invalid"]);
            git(dir, &["config", "commit.gpgsign", "false"]);
        };

        git(&remote, &["init", "--bare", "--initial-branch=main"]);
        git(&base, &["clone", "remote.git", "a"]);
        configure(&a);
        std::fs::write(a.join("one.gpg"), b"x").unwrap();
        git(&a, &["add", "."]);
        git(&a, &["commit", "-m", "one"]);

        let store = Store::at(&a);
        assert!(!store.git_status().unwrap().has_upstream);

        git(&a, &["push", "-u", "origin", "HEAD"]);
        let s = store.git_status().unwrap();
        assert_eq!((s.ahead, s.behind, s.has_upstream), (0, 0, true));

        // Another clone pushes, and we commit locally.
        git(&base, &["clone", "remote.git", "b"]);
        configure(&b);
        std::fs::write(b.join("two.gpg"), b"x").unwrap();
        git(&b, &["add", "."]);
        git(&b, &["commit", "-m", "two"]);
        git(&b, &["push"]);
        std::fs::write(a.join("three.gpg"), b"x").unwrap();
        git(&a, &["add", "."]);
        git(&a, &["commit", "-m", "three"]);

        store.git_fetch().unwrap();
        let s = store.git_status().unwrap();
        assert_eq!((s.ahead, s.behind), (1, 1));

        let outcome = store.git_sync().unwrap();
        assert_eq!((outcome.pulled, outcome.pushed), (1, 1));
        let s = store.git_status().unwrap();
        assert_eq!((s.ahead, s.behind), (0, 0));

        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn parses_ahead_behind() {
        assert_eq!(parse_ahead_behind("2\t1\n"), (2, 1));
        assert_eq!(parse_ahead_behind("0\t0\n"), (0, 0));
        assert_eq!(parse_ahead_behind(""), (0, 0));
    }

    #[test]
    fn strips_ansi() {
        assert_eq!(strip_ansi("\u{1b}[1m\u{1b}[37mhello\u{1b}[0m"), "hello");
    }
}
