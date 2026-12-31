//! One entry point for the interface: a command name and JSON arguments.

use crate::git::{arg, Error, Git, Result, Runtime};
use crate::{diff, github, ops, repo, scan, workspace};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

pub struct App {
    pub rt: Runtime,
    pub store: workspace::Store,
    tokens: Mutex<HashMap<String, (std::time::Instant, String)>>,
}

fn get<T: DeserializeOwned>(v: &Value, k: &str) -> Result<T> {
    serde_json::from_value(v.get(k).cloned().unwrap_or(Value::Null)).map_err(|e| Error::new(format!("{k}: {e}")))
}
fn out<T: Serialize>(v: T) -> Result<Value> {
    Ok(serde_json::to_value(v)?)
}

impl App {
    pub fn new(config_dir: Option<PathBuf>) -> Self {
        App { rt: Runtime::default(), store: workspace::Store::open(config_dir), tokens: Default::default() }
    }

    /// `gh auth token` is slow enough to notice, and refreshed tokens expire, so keep it briefly.
    fn token(&self, g: &Git, user: &str) -> Option<String> {
        let mut t = self.tokens.lock().unwrap();
        if let Some((at, tok)) = t.get(user) {
            if at.elapsed().as_secs() < 300 {
                return Some(tok.clone());
            }
        }
        let tok = github::token(g, user)?;
        t.insert(user.into(), (std::time::Instant::now(), tok.clone()));
        Some(tok)
    }

    /// Git set up with the identity and GitHub account of the calling workspace.
    fn git(&self, v: &Value, dir: &str, network: bool, commits: bool) -> Git<'_> {
        let mut g = Git::new(&self.rt, dir);
        g.op = v.get("op").and_then(Value::as_str).map(String::from);
        let Some(ws) = v.get("ws").and_then(Value::as_str).and_then(|id| self.store.find(id)) else { return g };
        let bare = Git { op: None, ..g.clone() };
        if commits {
            if let Some(id) = ws.identity.filter(|i| !i.email.trim().is_empty()) {
                if bare.maybe(&["config", "--local", "--get", "user.email"]).is_none() {
                    for (k, val) in [
                        ("GIT_CONFIG_COUNT", "2"),
                        ("GIT_CONFIG_KEY_0", "user.name"),
                        ("GIT_CONFIG_VALUE_0", id.name.as_str()),
                        ("GIT_CONFIG_KEY_1", "user.email"),
                        ("GIT_CONFIG_VALUE_1", id.email.as_str()),
                    ] {
                        g.env.push((k.into(), val.into()));
                    }
                }
            }
        }
        if network {
            if let Some(tok) = ws.github_user.filter(|u| !u.is_empty()).and_then(|u| self.token(&bare, &u)) {
                g.env.push(("GH_TOKEN".into(), tok));
            }
        }
        g
    }

    pub fn call(&self, cmd: &str, v: &Value) -> Result<Value> {
        let path = || get::<String>(v, "path");
        let git = || -> Result<Git> { Ok(self.git(v, &path()?, false, false)) };
        let net = |dir: &str| self.git(v, dir, true, true);
        match cmd {
            "config" => out(self.store.get()),
            "save_config" => out(self.store.set(get(v, "config")?)?),
            "home" => out(dirs::home_dir().map(|p| p.display().to_string())),

            "scan" => out(scan::scan(Path::new(&path()?))?),
            "summaries" => out(scan::summaries(&self.rt, &get::<Vec<String>>(v, "paths")?)),
            "list" => out(scan::list(&self.rt, &path()?)?),
            "read_file" => out(scan::read_file(&path()?)?),
            "probe" => {
                let p = path()?;
                let dir = Path::new(&p);
                if !dir.is_dir() {
                    return Err(Error::kind("missing", format!("Folder not found: {p}")));
                }
                let root = repo::root(&Git::new(&self.rt, &p)).ok();
                out(json!({ "path": p, "repo": scan::is_repo(dir), "root": root }))
            }

            "snapshot" => out(repo::snapshot(&git()?)?),
            "signature" => out(repo::signature(&git()?)?),
            "log" => out(repo::log(&git()?, &get(v, "query")?)?),
            "search" => out(repo::search(&git()?, &get::<String>(v, "query")?, 500)?),
            "commit" => out(repo::commit(&git()?, &get::<String>(v, "sha")?)?),
            "compare" => out(repo::compare(&git()?, &get::<String>(v, "a")?, &get::<String>(v, "b")?)?),
            "files_between" => out(repo::files_between(&git()?, &get::<String>(v, "a")?, &get::<String>(v, "b")?)?),
            "file_log" => out(repo::file_log(&git()?, &get::<String>(v, "file")?)?),
            "blame" => out(repo::blame(&git()?, &get::<String>(v, "file")?, get::<Option<String>>(v, "rev")?.as_deref())?),
            "read_at" => out(scan::read_at(&git()?, &get::<String>(v, "rev")?, &get::<String>(v, "file")?)?),
            "reflog" => out(repo::reflog(&git()?)?),
            "conflict" => out(ops::conflict(&git()?, &get::<String>(v, "file")?)?),
            "last_message" => out(git()?.maybe(&["log", "-1", "--format=%B"])),
            "config_get" => {
                let g = git()?;
                let read = |scope: &str, k: &str| g.maybe(&["config", scope, "--get", k]);
                let keys: Vec<String> = get(v, "keys")?;
                let mut m = serde_json::Map::new();
                for k in &keys {
                    m.insert(k.clone(), json!({ "local": read("--local", arg(k)?), "global": read("--global", k) }));
                }
                Ok(Value::Object(m))
            }
            "diff" => {
                let ctx: Option<u32> = get(v, "context")?;
                let ws: Option<bool> = get(v, "ignoreWs")?;
                out(diff::diff(&git()?, &get(v, "source")?, ops::inside(&get::<String>(v, "file")?)?, get::<Option<String>>(v, "old")?.as_deref(), ctx.unwrap_or(3), ws.unwrap_or(false))?)
            }
            "apply_lines" => {
                let g = Git { loud: true, ..git()? };
                let lock = self.rt.lock_for(&g.dir);
                let _l = lock.lock().unwrap_or_else(|e| e.into_inner());
                out(diff::apply(&g, &get(v, "diff")?, &get::<Vec<(usize, usize)>>(v, "picked")?, get(v, "mode")?)?)
            }
            "run" => out(ops::run(&net(&path()?), get(v, "action")?)?),

            "clone" => {
                let (parent, url, name): (String, String, String) = (get(v, "parent")?, get(v, "url")?, get(v, "name")?);
                if name.is_empty() || name.contains(['/', '\\']) || name == ".." {
                    return Err(Error::new("Enter a folder name without slashes."));
                }
                let g = Git { loud: true, ..net(&parent) };
                g.run(&["clone", "--progress", "--recurse-submodules", "--", arg(url.trim())?, arg(&name)?])?;
                out(Path::new(&parent).join(name).display().to_string())
            }
            "init" => {
                let p = path()?;
                std::fs::create_dir_all(&p)?;
                Git { loud: true, ..Git::new(&self.rt, &p) }.run(&["init"])?;
                out(p)
            }

            "pr" => github::pr(&net(&path()?), get(v, "action")?),
            "gh_base" => out(github::base_repo(&git()?)?),
            "gh_accounts" => out(github::accounts(&Git::new(&self.rt, dirs::home_dir().unwrap_or_default()))?),
            "gh_repos" => github::repos(&net(&dirs::home_dir().unwrap_or_default().display().to_string())),
            "gh_publish" => out(github::publish(&net(&path()?), &get::<String>(v, "name")?, get(v, "private")?, &get::<String>(v, "description")?)?),
            "avatars" => github::avatars(&net(&path()?)),

            "activity" => out(self.rt.log()),
            "progress" => out(self.rt.progress(&get::<String>(v, "id")?)),
            "cancel" => out(self.rt.cancel(&get::<String>(v, "id")?)),
            "open_url" => {
                let u: String = get(v, "url")?;
                if !(u.starts_with("https://") || u.starts_with("http://")) {
                    return Err(Error::new("Only web links can be opened."));
                }
                out(open::that_detached(u)?)
            }
            "reveal" => {
                let p = path()?;
                out(reveal(Path::new(&p))?)
            }
            "terminal" => out(terminal(&path()?)?),
            "editor" => out(editor(&get::<String>(v, "command")?, &path()?)?),
            _ => Err(Error::new(format!("Unknown command: {cmd}"))),
        }
    }
}

fn reveal(p: &Path) -> Result<()> {
    #[cfg(target_os = "macos")]
    Command::new("open").arg("-R").arg(p).spawn()?;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        Command::new("explorer").raw_arg(format!("/select,\"{}\"", p.display())).spawn()?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    open::that_detached(if p.is_dir() { p } else { p.parent().unwrap_or(p) })?;
    Ok(())
}

fn terminal(dir: &str) -> Result<()> {
    if !Path::new(dir).is_dir() {
        return Err(Error::kind("missing", format!("Folder not found: {dir}")));
    }
    #[cfg(target_os = "macos")]
    Command::new("open").args(["-a", "Terminal", dir]).spawn()?;
    #[cfg(windows)]
    if Command::new("wt").args(["-d", dir]).spawn().is_err() {
        Command::new("cmd").args(["/C", "start", "cmd"]).current_dir(dir).spawn()?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let list = ["x-terminal-emulator", "gnome-terminal", "konsole", "xfce4-terminal", "alacritty", "kitty", "xterm"];
        if !list.iter().any(|t| Command::new(t).current_dir(dir).spawn().is_ok()) {
            return Err(Error::new("No terminal program was found."));
        }
    }
    Ok(())
}

fn editor(command: &str, path: &str) -> Result<()> {
    let mut parts = command.split_whitespace();
    let program = parts.next().unwrap_or("code");
    let args: Vec<&str> = parts.collect();
    let run = |p: &str| {
        let mut c = Command::new(p);
        c.args(&args).arg(path);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000);
        }
        c.spawn()
    };
    // On Windows, VS Code and friends are .cmd shims.
    run(program).or_else(|_| run(&format!("{program}.cmd"))).map_err(|_| Error::kind("no-editor", format!("Could not start the editor “{program}”. Change it in Settings.")))?;
    Ok(())
}
