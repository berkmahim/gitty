//! Everything that changes a repository.

use crate::git::{arg, Error, Git, Result};
use crate::repo::{self, stashes};
use serde::{Deserialize, Serialize};
use std::path::{Component, Path};

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TodoItem {
    pub sha: String,
    /// pick, reword, squash, fixup or drop.
    pub action: String,
    #[serde(default)]
    pub message: Option<String>,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "kebab-case", rename_all_fields = "camelCase", tag = "do")]
pub enum Op {
    Stage { paths: Vec<String> },
    StageAll,
    Unstage { paths: Vec<String> },
    UnstageAll,
    Discard { tracked: Vec<String>, untracked: Vec<String> },
    Commit { message: String, #[serde(default)] amend: bool, #[serde(default)] signoff: bool, #[serde(default)] no_verify: bool, #[serde(default)] allow_empty: bool },
    Fetch { #[serde(default)] remote: Option<String>, #[serde(default)] prune: bool, #[serde(default)] background: bool },
    Pull { mode: String, #[serde(default)] remote: Option<String>, #[serde(default)] branch: Option<String> },
    Push { #[serde(default)] remote: Option<String>, #[serde(default)] branch: Option<String>, #[serde(default)] to: Option<String>, #[serde(default)] force: bool, #[serde(default)] upstream: bool, #[serde(default)] tags: bool },
    Checkout { target: String, kind: String, #[serde(default)] stash: bool },
    BranchCreate { name: String, start: Option<String>, checkout: bool },
    BranchRename { from: String, to: String },
    BranchDelete { name: String, force: bool },
    RemoteBranchDelete { remote: String, name: String },
    SetUpstream { branch: String, upstream: Option<String> },
    FastForward { branch: String, upstream: String },
    Merge { target: String, mode: String },
    Rebase { onto: String, #[serde(default)] autostash: bool },
    RebaseInteractive { base: Option<String>, todo: Vec<TodoItem> },
    CherryPick { shas: Vec<String>, #[serde(default)] no_commit: bool },
    Revert { sha: String, #[serde(default)] merge: bool },
    Reset { target: String, mode: String },
    Continue,
    Abort,
    Skip,
    TagCreate { name: String, target: String, message: Option<String> },
    TagDelete { name: String },
    TagPush { remote: String, name: String },
    TagDeleteRemote { remote: String, name: String },
    StashPush { message: Option<String>, untracked: bool, #[serde(default)] staged: bool, #[serde(default)] paths: Vec<String> },
    StashApply { sha: String, pop: bool },
    StashDrop { sha: String },
    StashBranch { sha: String, name: String },
    RemoteAdd { name: String, url: String },
    RemoteEdit { name: String, new_name: String, url: String },
    RemoteRemove { name: String },
    SubmoduleUpdate { path: Option<String> },
    SubmoduleAdd { url: String, path: String },
    WorktreeAdd { path: String, branch: String, create: bool },
    WorktreeRemove { path: String, force: bool },
    WorktreePrune,
    Bisect { action: String, #[serde(default)] bad: Option<String>, #[serde(default)] good: Option<String> },
    Ignore { pattern: String },
    PatchSave { sha: String, dest: String },
    PatchApply { file: String },
    ConfigSet { key: String, value: Option<String> },
    LfsTrack { pattern: String },
    LfsPull,
    Resolve { path: String, side: Option<String>, content: Option<String> },
}

/// HEAD before and after, so the interface can offer undo.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub before: repo::Head,
    pub after: repo::Head,
    pub output: String,
}

/// A repository-relative path that stays inside the repository.
pub fn inside(p: &str) -> Result<&str> {
    let bad = p.is_empty() || Path::new(p).components().any(|c| !matches!(c, Component::Normal(_) | Component::CurDir));
    if bad { Err(Error::new(format!("Path leaves the repository: {p}"))) } else { Ok(p) }
}

fn stash_ref(g: &Git, sha: &str) -> Result<String> {
    stashes(g)
        .iter()
        .find(|s| s.sha == sha)
        .map(|s| format!("stash@{{{}}}", s.index))
        .ok_or_else(|| Error::new("That stash no longer exists."))
}

/// `git merge` and friends report where they stopped in the operation files.
fn op_verb(g: &Git, flag: &str) -> Result<String> {
    let op = repo::operation(g).ok_or_else(|| Error::new("No operation is in progress."))?;
    match (op.kind.as_str(), flag) {
        ("bisect", _) => g.run(&["bisect", "reset"]),
        ("merge", "--skip") => Err(Error::new("A merge has no step to skip.")),
        ("merge", "--continue") => g.run(&["commit", "--no-edit"]),
        (kind, f) => g.run(&[kind, f]),
    }
}

pub fn run(g: &Git, op: Op) -> Result<Outcome> {
    let lock = g.rt.lock_for(&g.dir);
    // Fetching never touches the index, so it must not block staging or committing.
    let _guard = (!matches!(op, Op::Fetch { .. })).then(|| lock.lock().unwrap_or_else(|e| e.into_inner()));
    let g = &Git { loud: true, ..g.clone() };
    let quiet = &Git { loud: false, op: None, ..g.clone() };
    let before = repo::head(quiet);
    let output = perform(g, quiet, op, &before)?;
    Ok(Outcome { before, after: repo::head(quiet), output })
}

fn perform(g: &Git, quiet: &Git, op: Op, head: &repo::Head) -> Result<String> {
    Ok(match op {
        Op::Stage { paths } => g.with_paths(&["add", "-A"], &paths)?,
        Op::StageAll => g.run(&["add", "-A"])?,
        Op::Unstage { paths } => {
            if head.sha.is_some() {
                g.with_paths(&["reset", "-q"], &paths)?
            } else {
                g.with_paths(&["rm", "-q", "--cached", "-r"], &paths)?
            }
        }
        Op::UnstageAll => {
            if head.sha.is_some() {
                g.run(&["reset", "-q"])?
            } else {
                g.run(&["rm", "-q", "--cached", "-r", "--", "."])?
            }
        }
        Op::Discard { tracked, untracked } => {
            for p in &untracked {
                // Untracked files exist nowhere else, so they go to the trash instead of being deleted.
                trash::delete(g.dir.join(inside(p)?)).map_err(|e| Error::new(format!("Could not move {p} to the trash: {e}")))?;
            }
            g.with_paths(&["restore", "--worktree"], &tracked)?
        }
        Op::Commit { message, amend, signoff, no_verify, allow_empty } => {
            let mut a = vec!["commit", "-F", "-"];
            for (on, f) in [(amend, "--amend"), (signoff, "--signoff"), (no_verify, "--no-verify"), (allow_empty, "--allow-empty")] {
                if on {
                    a.push(f);
                }
            }
            g.run_in(&a, message.as_bytes())?
        }
        Op::Fetch { remote, prune, background } => {
            let mut g = g.clone();
            if background {
                g.loud = false;
                g.env.push(("GCM_INTERACTIVE".into(), "never".into()));
            }
            let mut a = vec!["fetch", "--progress"];
            if prune {
                a.push("--prune");
            }
            match &remote {
                Some(r) => a.push(arg(r)?),
                None => a.push("--all"),
            }
            g.run(&a)?
        }
        Op::Pull { mode, remote, branch } => {
            let how = match mode.as_str() {
                "rebase" => "--rebase",
                "ff-only" => "--ff-only",
                _ => "--no-rebase",
            };
            let mut a = vec!["pull", "--progress", how];
            if let (Some(r), Some(b)) = (&remote, &branch) {
                a.extend([arg(r)?, arg(b)?]);
            }
            g.run(&a)?
        }
        Op::Push { remote, branch, to, force, upstream, tags } => {
            let mut a = vec!["push", "--progress"];
            if force {
                a.extend(["--force-with-lease", "--force-if-includes"]);
            }
            if upstream {
                a.push("--set-upstream");
            }
            if tags {
                a.push("--tags");
            }
            let spec;
            if let Some(r) = &remote {
                a.push(arg(r)?);
                if let Some(b) = &branch {
                    spec = format!("refs/heads/{}:refs/heads/{}", arg(b)?, arg(to.as_deref().unwrap_or(b))?);
                    a.push(&spec);
                }
            }
            g.run(&a)?
        }
        Op::Checkout { target, kind, stash } => {
            arg(&target)?;
            let dirty = stash && !repo::status(quiet, true)?.files.is_empty();
            if dirty {
                g.run(&["stash", "push", "-u", "-m", &format!("Gitty: before switching to {target}")])?;
            }
            let res = match kind.as_str() {
                "branch" => g.run(&["switch", &target]),
                "remote" => {
                    let remotes = repo::remotes(quiet);
                    let local = remotes.iter().filter_map(|r| target.strip_prefix(&format!("{}/", r.name))).min_by_key(|s| s.len()).unwrap_or(&target);
                    if quiet.maybe(&["show-ref", "--verify", &format!("refs/heads/{local}")]).is_some() {
                        g.run(&["switch", local])
                    } else {
                        g.run(&["switch", "--track", "-c", local, &target])
                    }
                }
                _ => g.run(&["switch", "--detach", &target]),
            };
            if dirty {
                // Put the work back whether or not the switch succeeded.
                let popped = g.run(&["stash", "pop", "--index"]).or_else(|_| g.run(&["stash", "pop"]));
                res.as_ref().map_err(Clone::clone)?;
                popped.map_err(|e| Error::kind("conflict", format!("Switched, but your changes conflict here. They are also still in the stash list.\n{}", e.message)))?;
            }
            res?
        }
        Op::BranchCreate { name, start, checkout } => {
            let start = start.as_deref().unwrap_or("HEAD");
            if checkout {
                if head.sha.is_none() {
                    g.run(&["switch", "-c", arg(&name)?])?
                } else {
                    g.run(&["switch", "--no-track", "-c", arg(&name)?, arg(start)?])?
                }
            } else {
                g.run(&["branch", "--no-track", arg(&name)?, arg(start)?])?
            }
        }
        Op::BranchRename { from, to } => g.run(&["branch", "-m", arg(&from)?, arg(&to)?])?,
        Op::BranchDelete { name, force } => g.run(&["branch", if force { "-D" } else { "-d" }, arg(&name)?])?,
        Op::RemoteBranchDelete { remote, name } => g.run(&["push", arg(&remote)?, "--delete", &format!("refs/heads/{name}")])?,
        Op::SetUpstream { branch, upstream } => match upstream {
            Some(u) => g.run(&["branch", &format!("--set-upstream-to={u}"), arg(&branch)?])?,
            None => g.run(&["branch", "--unset-upstream", arg(&branch)?])?,
        },
        Op::FastForward { branch, upstream } => {
            if head.branch.as_deref() == Some(branch.as_str()) {
                g.run(&["merge", "--ff-only", arg(&upstream)?])?
            } else {
                g.run(&["fetch", ".", &format!("{}:refs/heads/{}", arg(&upstream)?, arg(&branch)?)])?
            }
        }
        Op::Merge { target, mode } => {
            let mut a = vec!["merge"];
            match mode.as_str() {
                "no-ff" => a.push("--no-ff"),
                "ff-only" => a.push("--ff-only"),
                "squash" => a.push("--squash"),
                _ => {}
            }
            a.push(arg(&target)?);
            g.run(&a)?
        }
        Op::Rebase { onto, autostash } => {
            let mut a = vec!["rebase"];
            if autostash {
                a.push("--autostash");
            }
            a.push(arg(&onto)?);
            g.run(&a)?
        }
        Op::RebaseInteractive { base, todo } => rebase_interactive(g, base.as_deref(), &todo)?,
        Op::CherryPick { shas, no_commit } => {
            let mut a = vec!["cherry-pick"];
            if no_commit {
                a.push("--no-commit");
            }
            for s in &shas {
                a.push(arg(s)?);
            }
            g.run(&a)?
        }
        Op::Revert { sha, merge } => {
            let mut a = vec!["revert", "--no-edit"];
            if merge {
                a.extend(["-m", "1"]);
            }
            a.push(arg(&sha)?);
            g.run(&a)?
        }
        Op::Reset { target, mode } => {
            let m = match mode.as_str() {
                "soft" => "--soft",
                "hard" => "--hard",
                "keep" => "--keep",
                _ => "--mixed",
            };
            g.run(&["reset", m, arg(&target)?])?
        }
        Op::Continue => op_verb(g, "--continue")?,
        Op::Abort => op_verb(g, "--abort")?,
        Op::Skip => op_verb(g, "--skip")?,
        Op::TagCreate { name, target, message } => match message.filter(|m| !m.trim().is_empty()) {
            Some(m) => g.run_in(&["tag", "-a", "-F", "-", arg(&name)?, arg(&target)?], m.as_bytes())?,
            None => g.run(&["tag", arg(&name)?, arg(&target)?])?,
        },
        Op::TagDelete { name } => g.run(&["tag", "-d", arg(&name)?])?,
        Op::TagPush { remote, name } => g.run(&["push", arg(&remote)?, &format!("refs/tags/{name}")])?,
        Op::TagDeleteRemote { remote, name } => g.run(&["push", arg(&remote)?, "--delete", &format!("refs/tags/{name}")])?,
        Op::StashPush { message, untracked, staged, paths } => {
            let mut a = vec!["stash", "push"];
            if staged {
                a.push("--staged");
            } else if untracked {
                a.push("--include-untracked");
            }
            if let Some(m) = message.as_deref().filter(|m| !m.trim().is_empty()) {
                a.extend(["-m", m]);
            }
            if paths.is_empty() {
                g.run(&a)?
            } else {
                g.with_paths(&a, &paths)?
            }
        }
        Op::StashApply { sha, pop } => {
            let r = stash_ref(quiet, &sha)?;
            let verb = if pop { "pop" } else { "apply" };
            // --index keeps staged files staged, but refuses when the index moved on.
            g.run(&["stash", verb, "--index", &r]).or_else(|_| g.run(&["stash", verb, &r]))?
        }
        Op::StashDrop { sha } => {
            let r = stash_ref(quiet, &sha)?;
            g.run(&["stash", "drop", &r])?
        }
        Op::StashBranch { sha, name } => {
            let r = stash_ref(quiet, &sha)?;
            g.run(&["stash", "branch", arg(&name)?, &r])?
        }
        Op::RemoteAdd { name, url } => {
            g.run(&["remote", "add", arg(&name)?, arg(&url)?])?;
            g.run(&["fetch", "--progress", &name])?
        }
        Op::RemoteEdit { name, new_name, url } => {
            g.run(&["remote", "set-url", arg(&name)?, arg(&url)?])?;
            if name != new_name {
                g.run(&["remote", "rename", &name, arg(&new_name)?])?;
            }
            String::new()
        }
        Op::RemoteRemove { name } => g.run(&["remote", "remove", arg(&name)?])?,
        Op::SubmoduleUpdate { path } => {
            let mut a = vec!["submodule", "update", "--init", "--recursive", "--progress"];
            if let Some(p) = &path {
                a.extend(["--", inside(p)?]);
            }
            g.run(&a)?
        }
        Op::SubmoduleAdd { url, path } => g.run(&["submodule", "add", "--", arg(&url)?, inside(&path)?])?,
        Op::WorktreeAdd { path, branch, create } => {
            if create {
                g.run(&["worktree", "add", "-b", arg(&branch)?, arg(&path)?])?
            } else {
                g.run(&["worktree", "add", arg(&path)?, arg(&branch)?])?
            }
        }
        Op::WorktreeRemove { path, force } => {
            let mut a = vec!["worktree", "remove"];
            if force {
                a.push("--force");
            }
            a.push(arg(&path)?);
            g.run(&a)?
        }
        Op::WorktreePrune => g.run(&["worktree", "prune"])?,
        Op::Bisect { action, bad, good } => match action.as_str() {
            "start" => g.run(&["bisect", "start", arg(bad.as_deref().unwrap_or("HEAD"))?, arg(good.as_deref().unwrap_or(""))?])?,
            "good" | "bad" | "skip" | "reset" => g.run(&["bisect", &action])?,
            _ => return Err(Error::new("Unknown bisect step.")),
        },
        Op::Ignore { pattern } => {
            let file = g.dir.join(".gitignore");
            let mut s = std::fs::read_to_string(&file).unwrap_or_default();
            if !s.lines().any(|l| l == pattern) {
                if !s.is_empty() && !s.ends_with('\n') {
                    s.push('\n');
                }
                s += &pattern;
                s.push('\n');
                std::fs::write(&file, s)?;
            }
            String::new()
        }
        Op::PatchSave { sha, dest } => {
            let patch = g.bytes(&["format-patch", "-1", "--stdout", arg(&sha)?])?;
            std::fs::write(&dest, patch)?;
            dest
        }
        Op::PatchApply { file } => {
            let head = std::fs::read(&file)?;
            // Mail-formatted patches carry an author and message; plain diffs do not.
            if head.starts_with(b"From ") { g.run(&["am", "--3way", arg(&file)?])? } else { g.run(&["apply", "--3way", arg(&file)?])? }
        }
        Op::ConfigSet { key, value } => match value.filter(|v| !v.is_empty()) {
            Some(v) => g.run(&["config", "--local", arg(&key)?, &v])?,
            None => {
                g.raw(&["config", "--local", "--unset", arg(&key)?])?;
                String::new()
            }
        },
        Op::LfsTrack { pattern } => {
            g.run(&["lfs", "install", "--local"])?;
            g.run(&["lfs", "track", arg(&pattern)?])?
        }
        Op::LfsPull => g.run(&["lfs", "pull"])?,
        Op::Resolve { path, side, content } => resolve(g, quiet, inside(&path)?, side.as_deref(), content)?,
    })
}

fn resolve(g: &Git, quiet: &Git, path: &str, side: Option<&str>, content: Option<String>) -> Result<String> {
    if let Some(text) = content {
        std::fs::write(g.dir.join(path), text)?;
    }
    if let Some(side) = side {
        let stage = if side == "ours" { ":2:" } else { ":3:" };
        if quiet.maybe(&["rev-parse", "-q", "--verify", &format!("{stage}{path}")]).is_none() {
            // The chosen side deleted this file.
            return g.run(&["rm", "-q", "-f", "--", path]);
        }
        g.run(&["checkout", if side == "ours" { "--ours" } else { "--theirs" }, "--", path])?;
    }
    g.run(&["add", "-A", "--", path])
}

fn rebase_interactive(g: &Git, base: Option<&str>, todo: &[TodoItem]) -> Result<String> {
    let dir = std::env::temp_dir().join(format!("gitty-rebase-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    std::fs::create_dir_all(&dir)?;
    // Git runs these through its own sh, on Windows too, so forward slashes and quotes work everywhere.
    let sh = |p: &Path| format!("'{}'", p.to_string_lossy().replace('\\', "/").replace('\'', r"'\''"));
    let mut text = String::new();
    let mut kept = false;
    for (i, t) in todo.iter().enumerate() {
        let verb = match t.action.as_str() {
            "drop" => {
                text += &format!("drop {}\n", arg(&t.sha)?);
                continue;
            }
            "squash" | "fixup" if !kept => return Err(Error::new("The oldest commit has nothing to be squashed into.")),
            "squash" if t.message.is_none() => "squash",
            "squash" | "fixup" => "fixup",
            _ => "pick",
        };
        kept = true;
        text += &format!("{verb} {}\n", arg(&t.sha)?);
        if let Some(m) = t.message.as_deref().filter(|_| t.action == "reword" || t.action == "squash") {
            let f = dir.join(format!("{i}.txt"));
            std::fs::write(&f, m)?;
            text += &format!("exec git commit --amend --allow-empty --no-verify -F {}\n", sh(&f));
        }
    }
    let file = dir.join("todo");
    std::fs::write(&file, text)?;
    let mut g = g.clone();
    g.env.push(("GIT_SEQUENCE_EDITOR".into(), format!("cp {}", sh(&file))));
    let mut a = vec!["rebase", "-i", "--autostash"];
    match base {
        Some(b) => a.push(arg(b)?),
        None => a.push("--root"),
    }
    let r = g.run(&a);
    // A paused rebase still needs the message files.
    if repo::operation(&g).is_none() {
        let _ = std::fs::remove_dir_all(&dir);
    }
    r
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Conflict {
    pub content: String,
    pub has_ours: bool,
    pub has_theirs: bool,
    pub binary: bool,
}

pub fn conflict(g: &Git, path: &str) -> Result<Conflict> {
    let bytes = std::fs::read(g.dir.join(inside(path)?)).unwrap_or_default();
    let has = |n: u8| g.maybe(&["rev-parse", "-q", "--verify", &format!(":{n}:{path}")]).is_some();
    let binary = bytes.contains(&0) || std::str::from_utf8(&bytes).is_err();
    Ok(Conflict { content: if binary { String::new() } else { String::from_utf8_lossy(&bytes).into_owned() }, has_ours: has(2), has_theirs: has(3), binary })
}
