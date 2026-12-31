//! Finding repositories below a plain folder, and browsing files.

use crate::diff::{data_url, image_mime};
use crate::git::{Error, Git, Result, Runtime};
use crate::repo;
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// Directories that are large and never hold a project of their own.
const SKIP: &[&str] = &[
    "node_modules", "target", "dist", "build", "vendor", "venv", ".venv", "__pycache__", "Pods", "DerivedData", "bower_components", "site-packages", "Library",
];
const MAX_DEPTH: usize = 7;

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Node {
    pub name: String,
    pub path: String,
    pub repo: bool,
    pub children: Vec<Node>,
}

pub fn is_repo(p: &Path) -> bool {
    let g = p.join(".git");
    // A .git file marks a submodule or linked worktree.
    g.is_file() || g.join("HEAD").exists()
}

fn name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string())
}

/// The tree of repositories below `root`. Directories without any repository are left out.
pub fn scan(root: &Path) -> Result<Node> {
    if !root.is_dir() {
        return Err(Error::kind("missing", format!("Folder not found: {}", root.display())));
    }
    Ok(walk(root, 0).unwrap_or(Node { name: name(root), path: root.display().to_string(), repo: false, children: vec![] }))
}

fn walk(dir: &Path, depth: usize) -> Option<Node> {
    let repo = is_repo(dir);
    let mut children = vec![];
    if depth < MAX_DEPTH {
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().into_owned();
                // file_type does not follow links, which also rules out loops.
                if e.file_type().map(|t| t.is_dir()).unwrap_or(false) && !n.starts_with('.') && !SKIP.contains(&n.as_str()) {
                    children.extend(walk(&e.path(), depth + 1));
                }
            }
        }
    }
    children.sort_by_key(|c| c.name.to_lowercase());
    (repo || !children.is_empty() || depth == 0).then(|| Node { name: name(dir), path: dir.display().to_string(), repo, children })
}

#[derive(Serialize, Default, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub path: String,
    pub branch: Option<String>,
    pub sha: Option<String>,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub changes: usize,
    pub conflicts: usize,
    pub last_subject: Option<String>,
    pub last_author: Option<String>,
    pub last_date: Option<i64>,
    pub remote: Option<String>,
    pub error: Option<String>,
}

pub fn summary(rt: &Runtime, path: &str) -> Summary {
    let g = Git::new(rt, path);
    match repo::status(&g, false) {
        Err(e) => Summary { path: path.into(), error: Some(e.message), ..Default::default() },
        Ok(s) => {
            let last = g.maybe(&["log", "-1", "--format=%s%x00%an%x00%ct"]).unwrap_or_default();
            let mut l = last.split('\0').map(String::from);
            Summary {
                path: path.into(),
                changes: s.files.len(),
                conflicts: s.files.iter().filter(|f| f.conflict.is_some()).count(),
                branch: s.head.branch,
                sha: s.head.sha,
                upstream: s.upstream,
                ahead: s.ahead,
                behind: s.behind,
                last_subject: l.next().filter(|s| !s.is_empty()),
                last_author: l.next(),
                last_date: l.next().and_then(|d| d.parse().ok()),
                remote: repo::remotes(&g).into_iter().find(|r| r.name == "origin").map(|r| r.url),
                error: None,
            }
        }
    }
}

pub fn summaries(rt: &Runtime, paths: &[String]) -> Vec<Summary> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out = std::sync::Mutex::new(vec![Summary::default(); paths.len()]);
    std::thread::scope(|s| {
        for _ in 0..paths.len().min(8) {
            s.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(p) = paths.get(i) else { break };
                let r = summary(rt, p);
                out.lock().unwrap()[i] = r;
            });
        }
    });
    out.into_inner().unwrap()
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub name: String,
    pub path: String,
    pub dir: bool,
    pub repo: bool,
    pub link: bool,
    pub size: u64,
    pub modified: u64,
    /// Git state letter, or for a directory the strongest state below it.
    pub state: Option<String>,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Listing {
    pub path: String,
    pub parent: Option<String>,
    /// The repository this directory belongs to.
    pub repo: Option<String>,
    pub items: Vec<Item>,
}

pub fn list(rt: &Runtime, path: &str) -> Result<Listing> {
    let dir = Path::new(path);
    let rd = std::fs::read_dir(dir).map_err(|e| Error::kind("missing", format!("{path}: {e}")))?;
    let repo_root = dir.ancestors().find(|a| is_repo(a)).map(PathBuf::from);
    let mut states: HashMap<String, String> = HashMap::new();
    if let Some(root) = &repo_root {
        let g = Git::new(rt, root);
        if let Ok(st) = repo::status(&g, true) {
            for f in st.files {
                let s = if f.conflict.is_some() { "!" } else if !f.work.is_empty() { &f.work } else { &f.index }.to_string();
                let full = root.join(&f.path);
                if let Ok(rel) = full.strip_prefix(dir) {
                    let mut parts = rel.components();
                    if let Some(first) = parts.next() {
                        let key = first.as_os_str().to_string_lossy().into_owned();
                        let nested = parts.next().is_some();
                        let v = if nested && s != "!" { "M".to_string() } else { s };
                        states.entry(key).and_modify(|e| if v == "!" { *e = v.clone() }).or_insert(v);
                    }
                }
            }
        }
    }
    let mut items: Vec<Item> = rd
        .flatten()
        .filter(|e| e.file_name() != ".git" && e.file_name() != ".DS_Store")
        .map(|e| {
            let p = e.path();
            let link = e.file_type().map(|t| t.is_symlink()).unwrap_or(false);
            let m = std::fs::metadata(&p).ok();
            let n = e.file_name().to_string_lossy().into_owned();
            let is_dir = m.as_ref().is_some_and(|m| m.is_dir());
            Item {
                state: states.get(&n).cloned(),
                repo: is_dir && is_repo(&p),
                dir: is_dir,
                link,
                size: m.as_ref().map(|m| m.len()).unwrap_or(0),
                modified: m.and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0),
                path: p.display().to_string(),
                name: n,
            }
        })
        .collect();
    items.sort_by_key(|i| (!i.dir, i.name.to_lowercase()));
    Ok(Listing { path: path.into(), parent: dir.parent().map(|p| p.display().to_string()), repo: repo_root.map(|r| r.display().to_string()), items })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Preview {
    Text { text: String, truncated: bool },
    Image { url: String },
    Binary { size: u64 },
}

fn preview(name: &str, bytes: Vec<u8>, size: u64) -> Preview {
    if let Some(m) = image_mime(name) {
        return Preview::Image { url: data_url(m, &bytes) };
    }
    if bytes[..bytes.len().min(8000)].contains(&0) {
        return Preview::Binary { size };
    }
    let cut = bytes.len().min(600_000);
    Preview::Text { text: String::from_utf8_lossy(&bytes[..cut]).into_owned(), truncated: size > cut as u64 }
}

pub fn read_file(path: &str) -> Result<Preview> {
    let size = std::fs::metadata(path)?.len();
    if size > 12 * 1024 * 1024 {
        return Ok(Preview::Binary { size });
    }
    Ok(preview(path, std::fs::read(path)?, size))
}

pub fn read_at(g: &Git, rev: &str, file: &str) -> Result<Preview> {
    let b = g.bytes(&["cat-file", "blob", &format!("{}:{file}", crate::git::arg(rev)?)])?;
    let n = b.len() as u64;
    Ok(preview(file, b, n))
}
