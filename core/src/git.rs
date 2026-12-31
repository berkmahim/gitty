//! Runs the system `git` (and `gh`) so the user's own credentials, hooks,
//! signing keys, LFS filters and configuration keep working unchanged.

use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize)]
pub struct Error {
    pub message: String,
    /// Machine-readable hint the interface uses to offer a next step.
    pub kind: String,
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn new(message: impl Into<String>) -> Self {
        Error { message: message.into(), kind: "error".into() }
    }
    pub fn kind(kind: &str, message: impl Into<String>) -> Self {
        Error { message: message.into(), kind: kind.into() }
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for Error {}
impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::new(e.to_string())
    }
}
impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error::new(e.to_string())
    }
}

#[derive(Clone, Serialize)]
pub struct LogEntry {
    pub id: u64,
    pub time: u64,
    pub dir: String,
    pub command: String,
    pub ok: bool,
    pub ms: u64,
    pub output: String,
}

#[derive(Default)]
struct Job {
    text: String,
    child: Option<Arc<Mutex<Child>>>,
    cancelled: bool,
}

/// State shared by every call: the activity log, running jobs and repo locks.
#[derive(Default)]
pub struct Runtime {
    log: Mutex<VecDeque<LogEntry>>,
    jobs: Mutex<HashMap<String, Job>>,
    locks: Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>,
    next: Mutex<u64>,
}

impl Runtime {
    pub fn log(&self) -> Vec<LogEntry> {
        self.log.lock().unwrap().iter().rev().cloned().collect()
    }
    pub fn progress(&self, op: &str) -> Option<String> {
        self.jobs.lock().unwrap().get(op).map(|j| j.text.clone())
    }
    pub fn cancel(&self, op: &str) {
        if let Some(job) = self.jobs.lock().unwrap().get_mut(op) {
            job.cancelled = true;
            if let Some(child) = &job.child {
                let _ = child.lock().unwrap().kill();
            }
        }
    }
    /// Writers to the same repository take turns, so they never fight over index.lock.
    pub fn lock_for(&self, dir: &Path) -> Arc<Mutex<()>> {
        let key = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
        self.locks.lock().unwrap().entry(key).or_default().clone()
    }
    fn record(&self, dir: &Path, command: String, ok: bool, ms: u64, output: &str) {
        let mut next = self.next.lock().unwrap();
        *next += 1;
        let mut log = self.log.lock().unwrap();
        if log.len() >= 300 {
            log.pop_front();
        }
        log.push_back(LogEntry {
            id: *next,
            time: SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
            dir: dir.display().to_string(),
            command: redact(&command),
            ok,
            ms,
            output: redact(&output.chars().take(4000).collect::<String>()),
        });
    }
}

/// Removes `user:token@` from any URL in the text.
pub fn redact(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("://") {
        let (head, tail) = rest.split_at(i + 3);
        out.push_str(head);
        let end = tail.find(|c: char| c == '/' || c.is_whitespace() || c == '\'').unwrap_or(tail.len());
        match tail[..end].rfind('@') {
            Some(at) if tail[..at].contains(':') => {
                out.push_str("***");
                rest = &tail[at..];
            }
            _ => rest = tail,
        }
    }
    out.push_str(rest);
    out
}

pub struct Output {
    pub code: i32,
    pub stdout: Vec<u8>,
    pub stderr: String,
}

#[derive(Clone)]
pub struct Git<'a> {
    pub rt: &'a Runtime,
    pub dir: PathBuf,
    pub env: Vec<(String, String)>,
    /// Shown in the activity log.
    pub loud: bool,
    /// Job id for progress and cancellation.
    pub op: Option<String>,
}

impl<'a> Git<'a> {
    pub fn new(rt: &'a Runtime, dir: impl Into<PathBuf>) -> Self {
        Git { rt, dir: dir.into(), env: vec![], loud: false, op: None }
    }

    pub fn exec(&self, program: &str, args: &[&str], stdin: Option<&[u8]>) -> Result<Output> {
        let mut cmd = Command::new(program);
        cmd.args(args)
            .current_dir(&self.dir)
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_EDITOR", "true")
            .env("GIT_MERGE_AUTOEDIT", "no")
            .env("LC_MESSAGES", "C")
            .env("LANGUAGE", "en")
            .env("GH_PROMPT_DISABLED", "1")
            .env("GH_NO_UPDATE_NOTIFIER", "1")
            .env("NO_COLOR", "1")
            .envs(self.env.iter().map(|(k, v)| (k, v)))
            .stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // A Gitty started from inside a hook or another repo must not inherit its target.
        for k in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_PREFIX"] {
            if !self.env.iter().any(|(e, _)| e == k) {
                cmd.env_remove(k);
            }
        }
        // Only for calls that name files: hooks may rely on pathspec globs.
        if args.contains(&"--") || args.contains(&"--pathspec-from-file=-") {
            cmd.env("GIT_LITERAL_PATHSPECS", "1");
        }
        if !self.loud {
            cmd.env("GIT_OPTIONAL_LOCKS", "0");
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }

        let started = Instant::now();
        let mut child = cmd.spawn().map_err(|e| {
            if !self.dir.is_dir() {
                Error::kind("missing", format!("Folder not found: {}", self.dir.display()))
            } else if e.kind() == std::io::ErrorKind::NotFound {
                Error::kind(&format!("no-{program}"), format!("`{program}` is not installed or not on PATH."))
            } else {
                e.into()
            }
        })?;

        let writer = stdin.map(|data| {
            let mut pipe = child.stdin.take().unwrap();
            let data = data.to_vec();
            std::thread::spawn(move || {
                let _ = pipe.write_all(&data);
            })
        });
        let mut out_pipe = child.stdout.take().unwrap();
        let mut err_pipe = child.stderr.take().unwrap();
        let out_thread = std::thread::spawn(move || {
            let mut buf = vec![];
            let _ = out_pipe.read_to_end(&mut buf);
            buf
        });

        let child = Arc::new(Mutex::new(child));
        if let Some(op) = &self.op {
            let mut jobs = self.rt.jobs.lock().unwrap();
            let job = jobs.entry(op.clone()).or_default();
            job.child = Some(child.clone());
            if job.cancelled {
                let _ = child.lock().unwrap().kill();
            }
        }
        let mut err = vec![];
        let mut chunk = [0u8; 4096];
        while let Ok(n) = err_pipe.read(&mut chunk) {
            if n == 0 {
                break;
            }
            err.extend_from_slice(&chunk[..n]);
            if let Some(op) = &self.op {
                let tail = String::from_utf8_lossy(&err[err.len().saturating_sub(400)..]).into_owned();
                if let Some(line) = tail.split(['\r', '\n']).rev().find(|l| !l.trim().is_empty()) {
                    if let Some(job) = self.rt.jobs.lock().unwrap().get_mut(op) {
                        job.text = redact(line.trim());
                    }
                }
            }
        }
        let status = loop {
            if let Some(s) = child.lock().unwrap().try_wait()? {
                break s;
            }
            std::thread::sleep(Duration::from_millis(4));
        };
        if let Some(w) = writer {
            let _ = w.join();
        }
        let stdout = out_thread.join().unwrap_or_default();
        // Progress lines end in \r; keep only what a terminal would leave visible.
        let stderr = String::from_utf8_lossy(&err)
            .split('\n')
            .map(|l| l.trim_end_matches('\r').rsplit('\r').next().unwrap_or(""))
            .collect::<Vec<_>>()
            .join("\n")
            .trim()
            .to_string();
        let code = status.code().unwrap_or(-1);
        let cancelled = match &self.op {
            Some(op) => self.rt.jobs.lock().unwrap().remove(op).map(|j| j.cancelled).unwrap_or(false),
            None => false,
        };
        if self.loud {
            let text = if stderr.is_empty() { String::from_utf8_lossy(&stdout[..stdout.len().min(4000)]).into_owned() } else { stderr.clone() };
            self.rt.record(&self.dir, format!("{program} {}", shell_join(args)), code == 0, started.elapsed().as_millis() as u64, &text);
        }
        if cancelled {
            return Err(Error::kind("cancelled", "Cancelled."));
        }
        Ok(Output { code, stdout, stderr })
    }

    pub fn raw(&self, args: &[&str]) -> Result<Output> {
        self.exec("git", args, None)
    }
    pub fn bytes(&self, args: &[&str]) -> Result<Vec<u8>> {
        let o = self.raw(args)?;
        if o.code != 0 {
            return Err(classify(&o));
        }
        Ok(o.stdout)
    }
    pub fn run(&self, args: &[&str]) -> Result<String> {
        Ok(String::from_utf8_lossy(&self.bytes(args)?).into_owned())
    }
    pub fn run_in(&self, args: &[&str], stdin: &[u8]) -> Result<String> {
        let o = self.exec("git", args, Some(stdin))?;
        if o.code != 0 {
            return Err(classify(&o));
        }
        Ok(String::from_utf8_lossy(&o.stdout).into_owned())
    }
    pub fn gh(&self, args: &[&str]) -> Result<String> {
        let o = self.exec("gh", args, None)?;
        if o.code != 0 {
            let mut e = classify(&o);
            if o.code == 4 || e.message.contains("gh auth login") {
                e.kind = "gh-auth".into();
            }
            return Err(e);
        }
        Ok(String::from_utf8_lossy(&o.stdout).into_owned())
    }
    /// Trimmed output, or None when git exits non-zero.
    pub fn maybe(&self, args: &[&str]) -> Option<String> {
        let o = self.raw(args).ok()?;
        (o.code == 0).then(|| String::from_utf8_lossy(&o.stdout).trim_end().to_string())
    }
    /// Runs a command over a NUL-separated path list, so long selections never hit argv limits.
    pub fn with_paths(&self, args: &[&str], paths: &[String]) -> Result<String> {
        if paths.is_empty() {
            return Ok(String::new());
        }
        let mut a = args.to_vec();
        a.extend(["--pathspec-from-file=-", "--pathspec-file-nul"]);
        self.run_in(&a, paths.join("\0").as_bytes())
    }
}

fn shell_join(args: &[&str]) -> String {
    args.iter()
        .map(|a| if a.is_empty() || a.contains([' ', '\n', '"', '*']) { format!("'{}'", a.replace('\n', "⏎")) } else { a.to_string() })
        .collect::<Vec<_>>()
        .join(" ")
}

fn classify(o: &Output) -> Error {
    let stdout = String::from_utf8_lossy(&o.stdout);
    let mut msg = o.stderr.clone();
    // Merge conflicts and hook output are reported on stdout.
    if msg.is_empty() || stdout.contains("CONFLICT") {
        msg = format!("{}\n{}", stdout.trim(), msg).trim().to_string();
    }
    if msg.is_empty() {
        msg = format!("Command failed with exit code {}.", o.code);
    }
    let has = |s: &str| msg.contains(s);
    let kind = if has("CONFLICT") || has("could not apply") || has("after resolving the conflicts") {
        "conflict"
    } else if has("would be overwritten by") || has("You have unstaged changes") || has("commit your changes or stash them") || has("contains uncommitted changes") {
        "dirty"
    } else if has("[rejected]") || has("non-fast-forward") || has("fetch first") {
        "rejected"
    } else if has("has no upstream branch") || has("no tracking information") {
        "no-upstream"
    } else if has("Authentication failed") || has("could not read Username") || has("Permission denied (publickey") || has("terminal prompts disabled") {
        "auth"
    } else if has("is not fully merged") {
        "unmerged"
    } else if has("not a git repository") {
        "not-repo"
    } else if has("Not possible to fast-forward") || has("Need to specify how to reconcile") {
        "diverged"
    } else if has("Please tell me who you are") {
        "identity"
    } else {
        "error"
    };
    Error::kind(kind, redact(&msg))
}

/// Rejects names that git would read as an option.
pub fn arg(s: &str) -> Result<&str> {
    if s.is_empty() || s.starts_with('-') || s.contains('\0') {
        return Err(Error::new(format!("Invalid name: “{s}”")));
    }
    Ok(s)
}

/// Apps opened from the Dock or a launcher get a bare PATH, which hides Homebrew,
/// `gh` and tools that hooks call. Ask the login shell for the real one.
pub fn adopt_shell_path() {
    #[cfg(unix)]
    {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into());
        let Ok(mut child) = Command::new(shell)
            .args(["-ilc", "printf '<<%s>>' \"$PATH\""])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        else {
            return;
        };
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(4) {
            match child.try_wait() {
                Ok(Some(_)) => {
                    let mut s = String::new();
                    let _ = child.stdout.take().unwrap().read_to_string(&mut s);
                    if let Some(p) = s.rsplit("<<").next().and_then(|t| t.split(">>").next()) {
                        if p.contains('/') {
                            std::env::set_var("PATH", p);
                        }
                    }
                    return;
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(15)),
                Err(_) => return,
            }
        }
        let _ = child.kill();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn redacts_only_credentials() {
        assert_eq!(redact("push https://me:tok@host/a.git now"), "push https://***@host/a.git now");
        assert_eq!(redact("https://host/a@b"), "https://host/a@b");
        assert_eq!(redact("ssh://git@host/a"), "ssh://git@host/a");
    }
    #[test]
    fn refuses_option_like_names() {
        assert!(arg("--upload-pack=x").is_err());
        assert!(arg("feature/x").is_ok());
    }
}
