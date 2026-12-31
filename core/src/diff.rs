//! Diff parsing, and building partial patches for hunk and line staging.

use crate::git::{arg, Error, Git, Result};
use crate::repo::EMPTY_TREE;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    /// " ", "+" or "-".
    pub t: String,
    pub text: String,
    pub old: Option<u32>,
    pub new: Option<u32>,
    /// The file ends here without a newline.
    #[serde(default)]
    pub no_eol: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Hunk {
    pub header: String,
    pub old_start: u32,
    pub new_start: u32,
    pub lines: Vec<Line>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FileDiff {
    pub path: String,
    pub old_path: Option<String>,
    pub added: bool,
    pub deleted: bool,
    pub mode: Option<String>,
    pub binary: bool,
    /// Cut short or not valid UTF-8: safe to read, not safe to stage from.
    pub partial: bool,
    pub hunks: Vec<Hunk>,
    pub old_image: Option<String>,
    pub new_image: Option<String>,
}

const MAX_LINES: usize = 12_000;
const MAX_IMAGE: usize = 12 * 1024 * 1024;

fn unquote(s: &str) -> String {
    let s = s.trim_end_matches('\t');
    let Some(inner) = s.strip_prefix('"').and_then(|s| s.strip_suffix('"')) else { return s.into() };
    let b = inner.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'\\' || i + 1 >= b.len() {
            out.push(b[i]);
            i += 1;
            continue;
        }
        i += 1;
        match b[i] {
            b'n' => out.push(b'\n'),
            b't' => out.push(b'\t'),
            b'r' => out.push(b'\r'),
            b'0'..=b'7' if i + 2 < b.len() => {
                out.push(b[i..i + 3].iter().fold(0u32, |a, c| a * 8 + (c - b'0') as u32) as u8);
                i += 2;
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn quote(prefix: &str, path: &str) -> String {
    if !path.contains(['"', '\\', '\n', '\t', '\r']) {
        return format!("{prefix}{path}");
    }
    let mut s = format!("\"{prefix}");
    for c in path.chars() {
        match c {
            '"' => s.push_str("\\\""),
            '\\' => s.push_str("\\\\"),
            '\n' => s.push_str("\\n"),
            '\t' => s.push_str("\\t"),
            '\r' => s.push_str("\\r"),
            c => s.push(c),
        }
    }
    s + "\""
}

fn side(p: &str, prefix: &str) -> String {
    p.strip_prefix(prefix).unwrap_or(p).into()
}

fn hunk_start(h: &str) -> Option<(u32, u32)> {
    let mut p = h.strip_prefix("@@ -")?.split(' ');
    let n = |s: &str| s.split(',').next().and_then(|x| x.parse().ok());
    Some((n(p.next()?)?, n(p.next()?.strip_prefix('+')?)?))
}

pub fn parse(bytes: &[u8]) -> Vec<FileDiff> {
    let lossy = std::str::from_utf8(bytes).is_err();
    let text = String::from_utf8_lossy(bytes);
    let mut files: Vec<FileDiff> = vec![];
    let (mut old, mut new) = (0u32, 0u32);
    // Lines left in the current hunk, so content that looks like a header is not misread.
    let (mut left_old, mut left_new) = (0u32, 0u32);
    let mut count = 0;
    let mut lines = text.split('\n').peekable();
    while let Some(l) = lines.next() {
        if left_old == 0 && left_new == 0 {
            if let Some(rest) = l.strip_prefix("diff --git ") {
                count = 0;
                // Without renames both halves are equal, which survives spaces in names.
                let half = rest.len() / 2;
                let guess = rest.get(half + 1..).unwrap_or(rest);
                files.push(FileDiff { path: side(&unquote(guess), "b/"), partial: lossy, ..Default::default() });
                continue;
            }
        }
        let Some(f) = files.last_mut() else { continue };
        if left_old > 0 || left_new > 0 {
            let Some(h) = f.hunks.last_mut() else { continue };
            let (t, body) = match l.chars().next() {
                Some(c @ (' ' | '+' | '-')) => (c, &l[1..]),
                None => (' ', ""),
                Some('\\') => {
                    if let Some(p) = h.lines.last_mut() {
                        p.no_eol = true;
                    }
                    continue;
                }
                _ => continue,
            };
            let mut line = Line { t: t.to_string(), text: body.into(), old: None, new: None, no_eol: false };
            if t != '+' {
                line.old = Some(old);
                old += 1;
                left_old = left_old.saturating_sub(1);
            }
            if t != '-' {
                line.new = Some(new);
                new += 1;
                left_new = left_new.saturating_sub(1);
            }
            count += 1;
            if count > MAX_LINES {
                f.partial = true;
            } else {
                h.lines.push(line);
            }
            if lines.peek().is_some_and(|n| n.starts_with('\\')) {
                lines.next();
                if let Some(p) = h.lines.last_mut() {
                    p.no_eol = true;
                }
            }
            continue;
        }
        if let Some((o, n)) = hunk_start(l) {
            let len = |i: usize| l.split(' ').nth(i).and_then(|s| s.split_once(',')).and_then(|(_, n)| n.parse().ok()).unwrap_or(1);
            (old, new, left_old, left_new) = (o, n, len(1), len(2));
            if count <= MAX_LINES {
                f.hunks.push(Hunk { header: l.into(), old_start: o, new_start: n, lines: vec![] });
            }
        } else if let Some(p) = l.strip_prefix("+++ ") {
            let p = unquote(p);
            if p != "/dev/null" {
                f.path = side(&p, "b/");
            }
        } else if let Some(p) = l.strip_prefix("--- ") {
            let p = unquote(p);
            if p != "/dev/null" && f.path.is_empty() {
                f.path = side(&p, "a/");
            }
        } else if let Some(p) = l.strip_prefix("rename from ") {
            f.old_path = Some(unquote(p));
        } else if let Some(p) = l.strip_prefix("rename to ") {
            f.path = unquote(p);
        } else if let Some(m) = l.strip_prefix("new file mode ") {
            f.added = true;
            f.mode = Some(m.trim().into());
        } else if let Some(m) = l.strip_prefix("deleted file mode ") {
            f.deleted = true;
            f.mode = Some(m.trim().into());
        } else if let Some(m) = l.strip_prefix("new mode ") {
            f.mode = Some(m.trim().into());
        } else if l.starts_with("Binary files ") || l == "GIT binary patch" {
            f.binary = true;
        }
    }
    files
}

#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Source {
    /// Working tree against the index.
    Unstaged,
    /// Index against HEAD (or the parent of HEAD when amending).
    Staged,
    Untracked,
    /// A commit against its first parent.
    Commit { sha: String },
    Range { a: String, b: String },
    /// A commit against the working tree.
    Against { sha: String },
}

pub fn diff(g: &Git, src: &Source, file: &str, old: Option<&str>, context: u32, ignore_ws: bool) -> Result<FileDiff> {
    let u = format!("-U{}", context.max(1));
    let mut a = vec!["-c", "core.quotepath=false", "diff", "--no-color", "--no-ext-diff", "--no-textconv", "--src-prefix=a/", "--dst-prefix=b/", "-M", &u];
    if ignore_ws {
        a.push("-w");
    }
    let parent;
    let (mut old_rev, mut new_rev): (Option<String>, Option<String>) = (None, None);
    match src {
        Source::Unstaged => old_rev = Some(":0".into()),
        Source::Staged => {
            a.push("--cached");
            old_rev = Some("HEAD".into());
            new_rev = Some(":0".into());
        }
        Source::Untracked => a.push("--no-index"),
        Source::Commit { sha } => {
            arg(sha)?;
            parent = g.maybe(&["rev-parse", "-q", "--verify", &format!("{sha}^1")]).unwrap_or_else(|| EMPTY_TREE.into());
            a.extend([parent.as_str(), sha.as_str()]);
            (old_rev, new_rev) = (Some(parent.clone()), Some(sha.clone()));
        }
        Source::Range { a: x, b: y } => {
            a.extend([arg(x)?, arg(y)?]);
            (old_rev, new_rev) = (Some(x.clone()), Some(y.clone()));
        }
        Source::Against { sha } => {
            a.push(arg(sha)?);
            old_rev = Some(sha.clone());
        }
    }
    a.push("--");
    if matches!(src, Source::Untracked) {
        a.push("/dev/null");
    }
    if let Some(o) = old {
        a.push(o);
    }
    a.push(file);
    let out = g.raw(&a)?;
    // --no-index exits 1 when the files differ.
    if out.code != 0 && !(out.code == 1 && matches!(src, Source::Untracked)) {
        return Err(Error::new(out.stderr));
    }
    let mut files = parse(&out.stdout);
    let i = files.iter().position(|f| f.path == file).unwrap_or(0);
    let mut d = if files.is_empty() { FileDiff::default() } else { files.swap_remove(i) };
    d.path = file.into();
    if d.binary {
        if let Some(mime) = image_mime(file) {
            let show = |rev: &Option<String>, name: &str| match rev {
                Some(r) => g.bytes(&["cat-file", "blob", &if r == ":0" { format!(":0:{name}") } else { format!("{r}:{name}") }]).ok(),
                None => std::fs::read(g.dir.join(name)).ok(),
            };
            let enc = |b: Option<Vec<u8>>| b.filter(|b| b.len() < MAX_IMAGE).map(|b| data_url(mime, &b));
            if !d.added {
                d.old_image = enc(show(&old_rev, old.unwrap_or(file)));
            }
            if !d.deleted {
                d.new_image = enc(show(&new_rev, file));
            }
        }
    }
    Ok(d)
}

pub fn image_mime(name: &str) -> Option<&'static str> {
    Some(match Path::new(name).extension()?.to_str()?.to_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        "avif" => "image/avif",
        _ => return None,
    })
}
pub fn data_url(mime: &str, b: &[u8]) -> String {
    format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(b))
}

#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub enum Apply {
    Stage,
    Unstage,
    Discard,
}

/// Builds a patch holding only the selected lines. `picked` pairs are (hunk, line).
pub fn build_patch(d: &FileDiff, picked: &[(usize, usize)], mode: Apply) -> Option<String> {
    let reverse = mode != Apply::Stage;
    let set: std::collections::HashSet<_> = picked.iter().copied().collect();
    let mut body = String::new();
    let mut shift: i64 = 0;
    let mut whole = true;
    for (hi, h) in d.hunks.iter().enumerate() {
        let mut lines: Vec<(char, &Line)> = vec![];
        for (li, l) in h.lines.iter().enumerate() {
            let t = l.t.chars().next().unwrap_or(' ');
            let on = set.contains(&(hi, li));
            // An unselected change must look the way the target file has it now.
            match (t, on) {
                (' ', _) => lines.push((' ', l)),
                (_, true) => lines.push((t, l)),
                ('-', false) => {
                    whole = false;
                    if !reverse {
                        lines.push((' ', l));
                    }
                }
                ('+', false) => {
                    whole = false;
                    if reverse {
                        lines.push((' ', l));
                    }
                }
                _ => {}
            }
        }
        if !lines.iter().any(|(t, _)| *t != ' ') {
            continue;
        }
        let olds = lines.iter().filter(|(t, _)| *t != '+').count() as i64;
        let news = lines.iter().filter(|(t, _)| *t != '-').count() as i64;
        // The side being patched keeps its real position; the other is derived from it.
        let (os, ns) = if reverse { (h.new_start as i64 - shift, h.new_start as i64) } else { (h.old_start as i64, h.old_start as i64 + shift) };
        let fix = |s: i64, n: i64| if n == 0 { 0.max(s) } else { s.max(1) };
        body += &format!("@@ -{},{olds} +{},{news} @@\n", fix(os, olds), fix(ns, news));
        shift += news - olds;
        for (i, (t, l)) in lines.iter().enumerate() {
            body.push(*t);
            body += &l.text;
            body.push('\n');
            // Only the final line of a side may lack its newline.
            let last = !lines[i + 1..].iter().any(|(u, _)| match t {
                '-' => *u != '+',
                '+' => *u != '-',
                _ => true,
            });
            if l.no_eol && last {
                body += "\\ No newline at end of file\n";
            }
        }
    }
    if body.is_empty() {
        return None;
    }
    let tab = if d.path.contains(' ') { "\t" } else { "" };
    let (a, b) = (quote("a/", &d.path), quote("b/", &d.path));
    let mode_line = d.mode.as_deref().unwrap_or("100644");
    let head = if d.added && !reverse {
        format!("diff --git {a} {b}\nnew file mode {mode_line}\n--- /dev/null\n+++ {b}{tab}\n")
    } else if d.deleted && whole {
        format!("diff --git {a} {b}\ndeleted file mode {mode_line}\n--- {a}{tab}\n+++ /dev/null\n")
    } else {
        format!("diff --git {a} {b}\n--- {a}{tab}\n+++ {b}{tab}\n")
    };
    Some(head + &body)
}

pub fn apply(g: &Git, d: &FileDiff, picked: &[(usize, usize)], mode: Apply) -> Result<()> {
    if d.partial || d.binary {
        return Err(Error::new("This diff cannot be applied line by line. Use the whole file instead."));
    }
    let patch = build_patch(d, picked, mode).ok_or_else(|| Error::new("No changed lines are selected."))?;
    let mut a = vec!["apply", "--whitespace=nowarn"];
    match mode {
        Apply::Stage => a.push("--cached"),
        Apply::Unstage => a.extend(["--cached", "--reverse"]),
        Apply::Discard => a.push("--reverse"),
    }
    a.push("-");
    g.run_in(&a, patch.as_bytes())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn content_that_looks_like_headers_stays_content() {
        let d = parse(b"diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1,2 +1,2 @@\n--- old\n+++ new\n ctx\n");
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].path, "x");
        assert_eq!(d[0].hunks[0].lines.len(), 3);
        assert_eq!(d[0].hunks[0].lines[0].text, "-- old");
    }
    #[test]
    fn several_files_and_quoted_names() {
        let d = parse("diff --git \"a/\\303\\247.txt\" \"b/\\303\\247.txt\"\n--- \"a/\\303\\247.txt\"\n+++ \"b/\\303\\247.txt\"\n@@ -1 +1 @@\n-a\n+b\n\\ No newline at end of file\ndiff --git a/y z b/y z\nnew file mode 100644\n".as_bytes());
        assert_eq!(d[0].path, "ç.txt");
        assert!(d[0].hunks[0].lines[1].no_eol);
        assert_eq!((d[1].path.as_str(), d[1].added), ("y z", true));
    }
}
