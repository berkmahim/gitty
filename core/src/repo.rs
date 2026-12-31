//! Read-only views of a repository.

use crate::git::{arg, Error, Git, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

pub const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

#[derive(Serialize, Default, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Head {
    pub branch: Option<String>,
    pub sha: Option<String>,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct FileStatus {
    pub path: String,
    pub old_path: Option<String>,
    /// Index state: M A D R C T or empty.
    pub index: String,
    /// Working tree state: M D T ? or empty.
    pub work: String,
    /// Conflict code such as UU, AA, DU.
    pub conflict: Option<String>,
    pub submodule: bool,
}

#[derive(Serialize, Default, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub head: Head,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub files: Vec<FileStatus>,
    pub truncated: bool,
}

#[derive(Serialize, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Branch {
    pub name: String,
    pub sha: String,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub gone: bool,
    pub current: bool,
    pub date: i64,
    pub subject: String,
    pub worktree: Option<String>,
}
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RemoteBranch {
    pub remote: String,
    pub name: String,
    pub sha: String,
    pub date: i64,
}
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Tag {
    pub name: String,
    pub sha: String,
    pub annotated: bool,
    pub date: i64,
    pub subject: String,
}
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Remote {
    pub name: String,
    pub url: String,
    pub push_url: Option<String>,
}
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Stash {
    pub index: usize,
    pub sha: String,
    pub parent: String,
    pub message: String,
    pub date: i64,
}
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Worktree {
    pub path: String,
    pub sha: Option<String>,
    pub branch: Option<String>,
    pub main: bool,
    pub current: bool,
    pub locked: bool,
    pub prunable: bool,
}
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Submodule {
    pub path: String,
    pub sha: String,
    /// ok, uninitialized, modified or conflict.
    pub state: String,
}
#[derive(Serialize, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Operation {
    /// merge, rebase, cherry-pick, revert, bisect or am.
    pub kind: String,
    pub step: Option<u32>,
    pub total: Option<u32>,
    pub branch: Option<String>,
    pub onto: Option<String>,
    pub message: Option<String>,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub path: String,
    pub name: String,
    pub status: Status,
    pub branches: Vec<Branch>,
    pub remote_branches: Vec<RemoteBranch>,
    pub tags: Vec<Tag>,
    pub remotes: Vec<Remote>,
    pub stashes: Vec<Stash>,
    pub worktrees: Vec<Worktree>,
    pub submodules: Vec<Submodule>,
    pub operation: Option<Operation>,
    pub lfs: bool,
    pub signature: String,
}

fn git_dir(g: &Git) -> Result<PathBuf> {
    Ok(PathBuf::from(g.run(&["rev-parse", "--absolute-git-dir"])?.trim_end()))
}

pub fn root(g: &Git) -> Result<String> {
    Ok(g.run(&["rev-parse", "--show-toplevel"])?.trim_end().to_string())
}

pub fn head(g: &Git) -> Head {
    Head {
        branch: g.maybe(&["symbolic-ref", "-q", "--short", "HEAD"]),
        sha: g.maybe(&["rev-parse", "-q", "--verify", "HEAD"]),
    }
}

pub fn status(g: &Git, untracked: bool) -> Result<Status> {
    let u = if untracked { "--untracked-files=all" } else { "--untracked-files=normal" };
    let out = g.run(&["status", "--porcelain=v2", "--branch", "-z", u])?;
    Ok(parse_status(&out))
}

pub fn parse_status(out: &str) -> Status {
    let mut s = Status::default();
    let mut it = out.split('\0');
    let state = |c: char| if c == '.' { String::new() } else { c.to_string() };
    while let Some(rec) = it.next() {
        if s.files.len() >= 5000 {
            s.truncated = true;
            break;
        }
        if let Some(h) = rec.strip_prefix("# ") {
            let (k, v) = h.split_once(' ').unwrap_or((h, ""));
            match k {
                "branch.oid" if v != "(initial)" => s.head.sha = Some(v.into()),
                "branch.head" if v != "(detached)" => s.head.branch = Some(v.into()),
                "branch.upstream" => s.upstream = Some(v.into()),
                "branch.ab" => {
                    let mut p = v.split(' ');
                    s.ahead = p.next().and_then(|x| x[1..].parse().ok()).unwrap_or(0);
                    s.behind = p.next().and_then(|x| x[1..].parse().ok()).unwrap_or(0);
                }
                _ => {}
            }
            continue;
        }
        let xy: Vec<char> = rec.chars().skip(2).take(2).collect();
        match rec.chars().next() {
            Some('1') => {
                let f: Vec<&str> = rec.splitn(9, ' ').collect();
                if f.len() == 9 {
                    s.files.push(FileStatus { path: f[8].into(), index: state(xy[0]), work: state(xy[1]), submodule: f[2].starts_with('S'), ..Default::default() });
                }
            }
            Some('2') => {
                let f: Vec<&str> = rec.splitn(10, ' ').collect();
                let old = it.next().map(String::from);
                if f.len() == 10 {
                    s.files.push(FileStatus { path: f[9].into(), old_path: old, index: state(xy[0]), work: state(xy[1]), ..Default::default() });
                }
            }
            Some('u') => {
                let f: Vec<&str> = rec.splitn(11, ' ').collect();
                if f.len() == 11 {
                    s.files.push(FileStatus { path: f[10].into(), conflict: Some(xy.iter().collect()), ..Default::default() });
                }
            }
            Some('?') => s.files.push(FileStatus { path: rec[2..].into(), work: "?".into(), ..Default::default() }),
            _ => {}
        }
    }
    s
}

fn track(s: &str) -> (u32, u32, bool) {
    let mut r = (0, 0, s == "gone");
    for part in s.split(", ") {
        if let Some(n) = part.strip_prefix("ahead ") {
            r.0 = n.parse().unwrap_or(0);
        }
        if let Some(n) = part.strip_prefix("behind ") {
            r.1 = n.parse().unwrap_or(0);
        }
    }
    r
}

/// Cheap fingerprint; the interface polls it and reloads only when it moves.
pub fn signature(g: &Git) -> Result<String> {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let st = g.bytes(&["status", "--porcelain=v2", "--branch", "-z", "--untracked-files=all"])?;
    st.hash(&mut h);
    // A file that stays "modified" can still change content.
    if let Ok(text) = std::str::from_utf8(&st) {
        for f in parse_status(text).files.iter().take(400) {
            if let Ok(m) = std::fs::metadata(g.dir.join(&f.path)) {
                m.len().hash(&mut h);
                m.modified().ok().hash(&mut h);
            }
        }
    }
    g.bytes(&["for-each-ref", "--format=%(refname) %(objectname)"])?.hash(&mut h);
    if let Ok(d) = git_dir(g) {
        for f in ["MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD", "rebase-merge/msgnum", "rebase-apply/next", "BISECT_LOG", "config"] {
            std::fs::read(d.join(f)).ok().hash(&mut h);
        }
    }
    Ok(format!("{:x}", h.finish()))
}

pub fn operation(g: &Git) -> Option<Operation> {
    let d = git_dir(g).ok()?;
    let read = |p: &str| std::fs::read_to_string(d.join(p)).ok().map(|s| s.trim().to_string());
    let num = |p: &str| read(p).and_then(|s| s.parse().ok());
    let short = |s: Option<String>| s.map(|s| s.trim_start_matches("refs/heads/").to_string());
    let message = read("MERGE_MSG").map(|m| m.lines().filter(|l| !l.starts_with('#')).collect::<Vec<_>>().join("\n").trim().to_string());
    let kind = |k: &str| Operation { kind: k.into(), message: message.clone(), ..Default::default() };
    if d.join("rebase-merge").is_dir() {
        return Some(Operation {
            step: num("rebase-merge/msgnum"),
            total: num("rebase-merge/end"),
            branch: short(read("rebase-merge/head-name")),
            onto: read("rebase-merge/onto"),
            ..kind("rebase")
        });
    }
    if d.join("rebase-apply").is_dir() {
        let am = d.join("rebase-apply/applying").exists();
        return Some(Operation {
            step: num("rebase-apply/next"),
            total: num("rebase-apply/last"),
            branch: short(read("rebase-apply/head-name")),
            onto: read("rebase-apply/onto"),
            ..kind(if am { "am" } else { "rebase" })
        });
    }
    for (f, k) in [("MERGE_HEAD", "merge"), ("CHERRY_PICK_HEAD", "cherry-pick"), ("REVERT_HEAD", "revert")] {
        if d.join(f).exists() {
            return Some(kind(k));
        }
    }
    // Between picks of a multi-commit sequence only the sequencer remains.
    if let Some(todo) = read("sequencer/todo") {
        return Some(kind(if todo.starts_with("revert") { "revert" } else { "cherry-pick" }));
    }
    d.join("BISECT_LOG").exists().then(|| Operation { kind: "bisect".into(), ..Default::default() })
}

pub fn snapshot(g: &Git) -> Result<Snapshot> {
    let path = root(g)?;
    let g = &Git { dir: PathBuf::from(&path), ..g.clone() };
    let mut branches = vec![];
    let mut remote_branches = vec![];
    let mut tags = vec![];
    let fmt = "--format=%(refname)%00%(objectname)%00%(*objectname)%00%(upstream:short)%00%(upstream:track,nobracket)%00%(HEAD)%00%(creatordate:unix)%00%(objecttype)%00%(worktreepath)%00%(symref)%00%(contents:subject)";
    let (status, refs, sig) = std::thread::scope(|s| {
        let a = s.spawn(|| status(g, true));
        let b = s.spawn(|| g.run(&["for-each-ref", fmt, "refs/heads", "refs/remotes", "refs/tags"]));
        let c = s.spawn(|| signature(g));
        (a.join().unwrap(), b.join().unwrap(), c.join().unwrap())
    });
    let remotes = remotes(g);
    for line in refs?.lines() {
        let f: Vec<&str> = line.split('\0').collect();
        if f.len() < 11 || !f[9].is_empty() {
            continue;
        }
        let date = f[6].parse().unwrap_or(0);
        if let Some(name) = f[0].strip_prefix("refs/heads/") {
            let (ahead, behind, gone) = track(f[4]);
            branches.push(Branch {
                name: name.into(),
                sha: f[1].into(),
                upstream: (!f[3].is_empty()).then(|| f[3].into()),
                ahead,
                behind,
                gone,
                current: f[5] == "*",
                date,
                subject: f[10].into(),
                worktree: (!f[8].is_empty()).then(|| f[8].into()),
            });
        } else if let Some(full) = f[0].strip_prefix("refs/remotes/") {
            // Remote names may contain slashes, so match against the configured ones.
            let remote = remotes.iter().map(|r| r.name.as_str()).filter(|r| full.starts_with(&format!("{r}/"))).max_by_key(|r| r.len());
            let (remote, name) = match remote {
                Some(r) => (r, &full[r.len() + 1..]),
                None => full.split_once('/').unwrap_or(("", full)),
            };
            remote_branches.push(RemoteBranch { remote: remote.into(), name: name.into(), sha: f[1].into(), date });
        } else if let Some(name) = f[0].strip_prefix("refs/tags/") {
            let annotated = f[7] == "tag";
            tags.push(Tag { name: name.into(), sha: if annotated && !f[2].is_empty() { f[2] } else { f[1] }.into(), annotated, date, subject: f[10].into() });
        }
    }
    tags.sort_by(|a, b| b.date.cmp(&a.date).then(b.name.cmp(&a.name)));
    let lfs = std::fs::read_to_string(Path::new(&path).join(".gitattributes")).map(|s| s.contains("filter=lfs")).unwrap_or(false);
    Ok(Snapshot {
        name: Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone()),
        status: status?,
        branches,
        remote_branches,
        tags,
        remotes,
        stashes: stashes(g),
        worktrees: worktrees(g, &path),
        submodules: submodules(g, &path),
        operation: operation(g),
        lfs,
        signature: sig?,
        path,
    })
}

pub fn remotes(g: &Git) -> Vec<Remote> {
    let mut map: BTreeMap<String, Remote> = BTreeMap::new();
    for rec in g.maybe(&["config", "-z", "--get-regexp", r"^remote\..*\.(url|pushurl)$"]).unwrap_or_default().split('\0') {
        let Some((key, value)) = rec.split_once('\n') else { continue };
        let Some((name, field)) = key.strip_prefix("remote.").and_then(|k| k.rsplit_once('.')) else { continue };
        let r = map.entry(name.into()).or_insert_with(|| Remote { name: name.into(), url: String::new(), push_url: None });
        if field == "url" {
            r.url = value.into();
        } else {
            r.push_url = Some(value.into());
        }
    }
    map.into_values().collect()
}

pub fn stashes(g: &Git) -> Vec<Stash> {
    g.maybe(&["stash", "list", "--format=%H%x00%P%x00%ct%x00%gs"])
        .unwrap_or_default()
        .lines()
        .enumerate()
        .filter_map(|(index, l)| {
            let f: Vec<&str> = l.splitn(4, '\0').collect();
            (f.len() == 4).then(|| Stash {
                index,
                sha: f[0].into(),
                parent: f[1].split(' ').next().unwrap_or("").into(),
                date: f[2].parse().unwrap_or(0),
                message: f[3].into(),
            })
        })
        .collect()
}

pub fn worktrees(g: &Git, current: &str) -> Vec<Worktree> {
    let out = g.maybe(&["worktree", "list", "--porcelain"]).unwrap_or_default();
    out.split("\n\n")
        .filter(|b| !b.trim().is_empty())
        .enumerate()
        .map(|(i, block)| {
            let mut w = Worktree { path: String::new(), sha: None, branch: None, main: i == 0, current: false, locked: false, prunable: false };
            for l in block.lines() {
                let (k, v) = l.split_once(' ').unwrap_or((l, ""));
                match k {
                    "worktree" => w.path = v.into(),
                    "HEAD" => w.sha = Some(v.into()),
                    "branch" => w.branch = Some(v.trim_start_matches("refs/heads/").into()),
                    "locked" => w.locked = true,
                    "prunable" => w.prunable = true,
                    _ => {}
                }
            }
            w.current = w.path == current;
            w
        })
        .collect()
}

pub fn submodules(g: &Git, root: &str) -> Vec<Submodule> {
    if !Path::new(root).join(".gitmodules").exists() {
        return vec![];
    }
    g.maybe(&["submodule", "status"])
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let state = match l.chars().next()? {
                '-' => "uninitialized",
                '+' => "modified",
                'U' => "conflict",
                _ => "ok",
            };
            let rest = l.get(1..)?;
            let (sha, tail) = rest.split_once(' ')?;
            let path = match tail.rfind(" (") {
                Some(i) if tail.ends_with(')') => &tail[..i],
                _ => tail,
            };
            Some(Submodule { path: path.into(), sha: sha.into(), state: state.into() })
        })
        .collect()
}

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Commit {
    pub sha: String,
    pub parents: Vec<String>,
    pub author: String,
    pub email: String,
    pub date: i64,
    pub committer: String,
    pub commit_date: i64,
    pub subject: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stash: Option<usize>,
}

const LOG_FMT: &str = "--format=%H%x1f%P%x1f%an%x1f%ae%x1f%at%x1f%cn%x1f%ct%x1f%s";

fn parse_log(out: &str) -> Vec<Commit> {
    out.split('\0')
        .filter_map(|r| {
            let f: Vec<&str> = r.trim_start_matches('\n').splitn(8, '\x1f').collect();
            (f.len() == 8).then(|| Commit {
                sha: f[0].into(),
                parents: f[1].split(' ').filter(|p| !p.is_empty()).map(String::from).collect(),
                author: f[2].into(),
                email: f[3].into(),
                date: f[4].parse().unwrap_or(0),
                committer: f[5].into(),
                commit_date: f[6].parse().unwrap_or(0),
                subject: f[7].trim_end().into(),
                stash: None,
            })
        })
        .collect()
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct LogQuery {
    pub limit: usize,
    /// Only these refs; empty means every branch, remote branch and tag.
    pub only: Vec<String>,
    pub hidden: Vec<String>,
    pub first_parent: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogPage {
    pub commits: Vec<Commit>,
    pub more: bool,
}

pub fn log(g: &Git, q: &LogQuery) -> Result<LogPage> {
    let limit = q.limit.max(1);
    let n = format!("-n{}", limit + 1);
    let mut a: Vec<String> = ["log", "-z", "--date-order", LOG_FMT, &n].iter().map(|s| s.to_string()).collect();
    if q.first_parent {
        a.push("--first-parent".into());
    }
    let st = if q.only.is_empty() { stashes(g) } else { vec![] };
    if q.only.is_empty() {
        for h in &q.hidden {
            a.push(format!("--exclude={h}"));
        }
        a.push("--branches".into());
        for h in &q.hidden {
            a.push(format!("--exclude={h}"));
        }
        a.push("--remotes".into());
        for h in &q.hidden {
            a.push(format!("--exclude={h}"));
        }
        a.push("--tags".into());
        if g.maybe(&["rev-parse", "-q", "--verify", "HEAD"]).is_some() {
            a.push("HEAD".into());
        }
        a.extend(st.iter().map(|s| s.sha.clone()));
    } else {
        for r in &q.only {
            a.push(arg(r)?.into());
        }
    }
    a.push("--".into());
    let out = g.run(&a.iter().map(String::as_str).collect::<Vec<_>>())?;
    let mut commits = parse_log(&out);
    let more = commits.len() > limit;
    commits.truncate(limit);
    if !st.is_empty() {
        // A stash is a merge of helper commits; show it as one node on its base.
        let by: HashMap<&str, usize> = st.iter().map(|s| (s.sha.as_str(), s.index)).collect();
        let mut helpers = HashSet::new();
        for c in &mut commits {
            if let Some(i) = by.get(c.sha.as_str()) {
                helpers.extend(c.parents.drain(1.min(c.parents.len())..));
                c.stash = Some(*i);
            }
        }
        commits.retain(|c| !helpers.contains(&c.sha));
    }
    Ok(LogPage { commits, more })
}

/// Searches the whole history. Prefixes: `author:`, `file:`, `code:`; a bare hex string also matches a SHA.
pub fn search(g: &Git, query: &str, limit: usize) -> Result<Vec<Commit>> {
    let q = query.trim();
    let n = format!("-n{limit}");
    let base = ["log", "-z", "--all", LOG_FMT, &n, "-i", "--fixed-strings"];
    let go = |extra: &[&str]| -> Result<Vec<Commit>> { Ok(parse_log(&g.run(&[&base[..], extra].concat())?)) };
    if let Some(v) = q.strip_prefix("author:") {
        return go(&[&format!("--author={}", v.trim())]);
    }
    if let Some(v) = q.strip_prefix("file:") {
        let glob = format!(":(icase,glob)**/*{}*", v.trim());
        return Ok(parse_log(&g.run(&["log", "-z", "--all", LOG_FMT, &n, &glob])?));
    }
    if let Some(v) = q.strip_prefix("code:") {
        return Ok(parse_log(&g.run(&["log", "-z", "--all", LOG_FMT, &n, &format!("-S{}", v.trim())])?));
    }
    let mut all = vec![];
    if q.len() >= 4 && q.chars().all(|c| c.is_ascii_hexdigit()) {
        if let Some(sha) = g.maybe(&["rev-parse", "-q", "--verify", &format!("{q}^{{commit}}")]) {
            all.extend(parse_log(&g.run(&["log", "-z", "-n1", LOG_FMT, &sha])?));
        }
    }
    all.extend(go(&[&format!("--grep={q}")])?);
    all.extend(go(&[&format!("--author={q}")])?);
    let mut seen = HashSet::new();
    all.retain(|c| seen.insert(c.sha.clone()));
    all.sort_by_key(|c| -c.commit_date);
    Ok(all)
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ChangedFile {
    pub path: String,
    pub old_path: Option<String>,
    pub status: String,
    /// None for binary files.
    pub added: Option<u32>,
    pub removed: Option<u32>,
}

/// Parses `--raw --numstat -z`: raw records first, then line counts.
fn parse_raw_numstat(out: &str) -> Vec<ChangedFile> {
    let mut files: Vec<ChangedFile> = vec![];
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut it = out.split('\0');
    while let Some(tok) = it.next() {
        let tok = tok.trim_start_matches('\n');
        if tok.is_empty() {
            continue;
        }
        if tok.starts_with(':') {
            let code = tok.rsplit(' ').next().unwrap_or("M").chars().next().unwrap_or('M');
            let first = it.next().unwrap_or("").to_string();
            let (path, old_path) = if code == 'R' || code == 'C' { (it.next().unwrap_or("").to_string(), Some(first)) } else { (first, None) };
            at.insert(path.clone(), files.len());
            files.push(ChangedFile { path, old_path, status: code.to_string(), added: None, removed: None });
        } else {
            let f: Vec<&str> = tok.splitn(3, '\t').collect();
            if f.len() < 3 {
                continue;
            }
            let path = if f[2].is_empty() {
                it.next();
                it.next().unwrap_or("").to_string()
            } else {
                f[2].to_string()
            };
            if let Some(i) = at.get(&path) {
                files[*i].added = f[0].parse().ok();
                files[*i].removed = f[1].parse().ok();
            }
        }
    }
    files
}

pub fn files_between(g: &Git, a: &str, b: &str) -> Result<Vec<ChangedFile>> {
    Ok(parse_raw_numstat(&g.run(&["diff-tree", "-r", "-M", "--no-commit-id", "--raw", "--numstat", "-z", arg(a)?, arg(b)?])?))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitDetail {
    pub sha: String,
    pub parents: Vec<String>,
    pub author: String,
    pub email: String,
    pub date: i64,
    pub committer: String,
    pub committer_email: String,
    pub commit_date: i64,
    pub message: String,
    /// G good, B bad, U unknown trust, E cannot check, N none.
    pub signature: String,
    pub signer: String,
    pub files: Vec<ChangedFile>,
    pub branches: Vec<String>,
}

pub fn commit(g: &Git, sha: &str) -> Result<CommitDetail> {
    let out = g.run(&["log", "-1", "--format=%H%x00%P%x00%an%x00%ae%x00%at%x00%cn%x00%ce%x00%ct%x00%G?%x00%GS%x00%B", arg(sha)?, "--"])?;
    let f: Vec<&str> = out.splitn(11, '\0').collect();
    if f.len() < 11 {
        return Err(Error::new("Commit could not be read."));
    }
    let parents: Vec<String> = f[1].split(' ').filter(|p| !p.is_empty()).map(String::from).collect();
    let files = match parents.first() {
        Some(p) => files_between(g, p, f[0])?,
        None => parse_raw_numstat(&g.run(&["diff-tree", "--root", "-r", "-M", "--no-commit-id", "--raw", "--numstat", "-z", f[0]])?),
    };
    let branches = g
        .maybe(&["for-each-ref", "--count=20", "--contains", f[0], "--format=%(refname:short)", "refs/heads", "refs/remotes"])
        .unwrap_or_default()
        .lines()
        .map(String::from)
        .collect();
    Ok(CommitDetail {
        sha: f[0].into(),
        parents,
        author: f[2].into(),
        email: f[3].into(),
        date: f[4].parse().unwrap_or(0),
        committer: f[5].into(),
        committer_email: f[6].into(),
        commit_date: f[7].parse().unwrap_or(0),
        signature: f[8].into(),
        signer: f[9].into(),
        message: f[10].trim_end().into(),
        files,
        branches,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Comparison {
    pub ahead: Vec<Commit>,
    pub behind: Vec<Commit>,
    pub files: Vec<ChangedFile>,
    pub base: Option<String>,
}

/// What `b` adds on top of `a`, as a pull request would show it.
pub fn compare(g: &Git, a: &str, b: &str) -> Result<Comparison> {
    let (a, b) = (arg(a)?, arg(b)?);
    let list = |r: String| -> Result<Vec<Commit>> { Ok(parse_log(&g.run(&["log", "-z", "-n500", LOG_FMT, &r, "--"])?)) };
    let base = g.maybe(&["merge-base", a, b]);
    Ok(Comparison { ahead: list(format!("{a}..{b}"))?, behind: list(format!("{b}..{a}"))?, files: files_between(g, base.as_deref().unwrap_or(a), b)?, base })
}

pub fn file_log(g: &Git, file: &str) -> Result<Vec<Commit>> {
    Ok(parse_log(&g.run(&["log", "-z", "-n500", "--follow", LOG_FMT, "--", file])?))
}

#[derive(Serialize)]
pub struct BlameLine {
    pub sha: String,
    pub author: String,
    pub date: i64,
    pub summary: String,
    pub line: u32,
    pub text: String,
}

pub fn blame(g: &Git, file: &str, rev: Option<&str>) -> Result<Vec<BlameLine>> {
    let mut a = vec!["blame", "--line-porcelain"];
    if let Some(r) = rev {
        a.push(arg(r)?);
    }
    a.extend(["--", file]);
    let out = g.run(&a)?;
    let mut lines = vec![];
    let mut cur = BlameLine { sha: String::new(), author: String::new(), date: 0, summary: String::new(), line: 0, text: String::new() };
    let mut header = true;
    for l in out.split('\n') {
        if let Some(t) = l.strip_prefix('\t') {
            lines.push(BlameLine { text: t.trim_end_matches('\r').into(), sha: cur.sha.clone(), author: cur.author.clone(), summary: cur.summary.clone(), ..cur });
            header = true;
        } else if header {
            let mut p = l.split(' ');
            cur.sha = p.next().unwrap_or("").into();
            cur.line = p.nth(1).and_then(|n| n.parse().ok()).unwrap_or(0);
            header = false;
        } else if let Some(v) = l.strip_prefix("author ") {
            cur.author = v.into();
        } else if let Some(v) = l.strip_prefix("author-time ") {
            cur.date = v.parse().unwrap_or(0);
        } else if let Some(v) = l.strip_prefix("summary ") {
            cur.summary = v.into();
        }
    }
    Ok(lines)
}

#[derive(Serialize)]
pub struct Reflog {
    pub sha: String,
    pub selector: String,
    pub action: String,
    pub date: i64,
    pub subject: String,
}

pub fn reflog(g: &Git) -> Result<Vec<Reflog>> {
    // %gd prints an index here because no date format is requested.
    let out = g.maybe(&["reflog", "-n500", "--format=%H%x00%gd%x00%gs%x00%ct%x00%s"]).unwrap_or_default();
    Ok(out
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.splitn(5, '\0').collect();
            (f.len() == 5).then(|| Reflog { sha: f[0].into(), selector: f[1].into(), action: f[2].into(), date: f[3].parse().unwrap_or(0), subject: f[4].into() })
        })
        .collect())
}
