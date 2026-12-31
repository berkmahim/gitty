//! End-to-end checks against the real git binary in throwaway repositories.
use gitty_core::App;
use serde_json::{json, Value};
use std::path::Path;
use tempfile::TempDir;

struct T {
    app: App,
    dir: TempDir,
}
impl T {
    fn new() -> Self {
        // Keep the developer's own git configuration out of the results.
        std::env::set_var("GIT_CONFIG_GLOBAL", if cfg!(windows) { "NUL" } else { "/dev/null" });
        std::env::set_var("GIT_CONFIG_NOSYSTEM", "1");
        let dir = TempDir::new().unwrap();
        let app = App::new(Some(dir.path().join("cfg")));
        T { app, dir }
    }
    fn p(&self, n: &str) -> String {
        self.dir.path().canonicalize().unwrap().join(n).display().to_string().trim_start_matches(r"\\?\").to_string()
    }
    fn repo(&self, n: &str) -> String {
        let p = self.p(n);
        self.ok("init", json!({ "path": p }));
        for (k, v) in [("user.name", "Tess"), ("user.email", "t@example.com"), ("commit.gpgsign", "false"), ("core.autocrlf", "false")] {
            self.run(&p, json!({"do": "config-set", "key": k, "value": v}));
        }
        // init.defaultBranch differs between machines.
        self.git(&p, &["symbolic-ref", "HEAD", "refs/heads/main"]);
        p
    }
    fn ok(&self, cmd: &str, a: Value) -> Value {
        self.app.call(cmd, &a).unwrap_or_else(|e| panic!("{cmd} {a}: [{}] {}", e.kind, e.message))
    }
    fn run(&self, p: &str, action: Value) -> Value {
        self.ok("run", json!({ "path": p, "action": action }))
    }
    fn err(&self, p: &str, action: Value) -> String {
        self.app.call("run", &json!({ "path": p, "action": action })).unwrap_err().kind
    }
    fn git(&self, p: &str, a: &[&str]) -> String {
        gitty_core::git::Git::new(&self.app.rt, p).run(a).unwrap()
    }
    fn write(&self, p: &str, f: &str, s: &str) {
        let f = Path::new(p).join(f);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, s).unwrap();
    }
    fn read(&self, p: &str, f: &str) -> String {
        std::fs::read_to_string(Path::new(p).join(f)).unwrap()
    }
    fn commit(&self, p: &str, f: &str, s: &str, m: &str) -> String {
        self.write(p, f, s);
        self.run(p, json!({"do": "stage-all"}));
        let o = self.run(p, json!({"do": "commit", "message": m}));
        o["after"]["sha"].as_str().unwrap().to_string()
    }
    fn snap(&self, p: &str) -> Value {
        self.ok("snapshot", json!({ "path": p }))
    }
    fn subjects(&self, p: &str) -> Vec<String> {
        self.git(p, &["log", "--format=%s"]).lines().map(String::from).collect()
    }
    fn diff(&self, p: &str, source: Value, f: &str) -> Value {
        self.ok("diff", json!({ "path": p, "source": source, "file": f }))
    }
    fn lines(&self, p: &str, d: &Value, mode: &str, pick: impl Fn(&str, &str) -> bool) {
        let mut picked = vec![];
        for (h, hunk) in d["hunks"].as_array().unwrap().iter().enumerate() {
            for (i, l) in hunk["lines"].as_array().unwrap().iter().enumerate() {
                if l["t"] != " " && pick(l["t"].as_str().unwrap(), l["text"].as_str().unwrap()) {
                    picked.push((h, i));
                }
            }
        }
        self.ok("apply_lines", json!({ "path": p, "diff": d, "picked": picked, "mode": mode }));
    }
}

#[test]
fn stage_commit_amend_undo() {
    let t = T::new();
    let r = t.repo("a");
    t.write(&r, "bir iki.txt", "x\n");
    t.write(&r, "ç/ş.txt", "y\n");
    t.run(&r, json!({"do": "stage", "paths": ["ç/ş.txt"]}));
    let s = t.snap(&r);
    let f = s["status"]["files"].as_array().unwrap();
    assert!(f.iter().any(|f| f["path"] == "ç/ş.txt" && f["index"] == "A"), "{f:?}");
    assert!(f.iter().any(|f| f["path"] == "bir iki.txt" && f["work"] == "?"));
    // Unstaging works before the first commit too.
    t.run(&r, json!({"do": "unstage", "paths": ["ç/ş.txt"]}));
    assert_eq!(t.snap(&r)["status"]["files"][0]["index"], "");
    let a = t.commit(&r, "x", "1\n", "first\n\n#not a comment");
    assert_eq!(t.ok("last_message", json!({"path": r})), "first\n\n#not a comment");
    let o = t.run(&r, json!({"do": "commit", "message": "renamed", "amend": true}));
    assert_eq!(o["before"]["sha"], a.as_str());
    assert_eq!(t.subjects(&r), ["renamed"]);
    t.commit(&r, "x", "2\n", "second");
    t.run(&r, json!({"do": "reset", "target": "HEAD~1", "mode": "soft"}));
    assert_eq!(t.snap(&r)["status"]["files"][0]["index"], "M");
}

#[test]
fn line_level_staging() {
    let t = T::new();
    let r = t.repo("a");
    let base: String = (1..=30).map(|i| format!("l{i}\n")).collect();
    t.commit(&r, "f f.txt", &base, "base");
    let edited = base.replace("l2\n", "L2\nnew\n").replace("l15\n", "").replace("l28\n", "L28\n");
    t.write(&r, "f f.txt", &edited);

    let d = t.diff(&r, json!({"kind": "unstaged"}), "f f.txt");
    assert_eq!(d["hunks"].as_array().unwrap().len(), 3);
    // Stage only the added line of the first hunk and the last hunk.
    t.lines(&r, &d, "stage", |_, s| s == "new" || s.ends_with("28"));
    assert_eq!(t.git(&r, &["show", ":f f.txt"]), base.replace("l2\n", "l2\nnew\n").replace("l28\n", "L28\n"));

    let d = t.diff(&r, json!({"kind": "staged"}), "f f.txt");
    t.lines(&r, &d, "unstage", |_, s| s == "new");
    assert_eq!(t.git(&r, &["show", ":f f.txt"]), base.replace("l28\n", "L28\n"));

    let d = t.diff(&r, json!({"kind": "unstaged"}), "f f.txt");
    t.lines(&r, &d, "discard", |_, s| s == "l15");
    assert_eq!(t.read(&r, "f f.txt"), base.replace("l2\n", "L2\nnew\n").replace("l28\n", "L28\n"));
}

#[test]
fn line_staging_edge_files() {
    let t = T::new();
    let r = t.repo("a");
    t.commit(&r, "noeol", "a\nb", "base");
    t.write(&r, "noeol", "a\nB\nc");
    let d = t.diff(&r, json!({"kind": "unstaged"}), "noeol");
    t.lines(&r, &d, "stage", |_, _| true);
    assert_eq!(t.git(&r, &["show", ":noeol"]), "a\nB\nc");

    // Part of a new file, then part of that taken back.
    t.write(&r, "yeni dosya", "1\n2\n3\n");
    let d = t.diff(&r, json!({"kind": "untracked"}), "yeni dosya");
    assert_eq!(d["added"], true);
    t.lines(&r, &d, "stage", |_, s| s != "2");
    assert_eq!(t.git(&r, &["show", ":yeni dosya"]), "1\n3\n");
    let d = t.diff(&r, json!({"kind": "staged"}), "yeni dosya");
    t.lines(&r, &d, "unstage", |_, s| s == "3");
    assert_eq!(t.git(&r, &["show", ":yeni dosya"]), "1\n");

    // Part of a deletion.
    t.commit(&r, "gone", "1\n2\n3\n", "gone");
    std::fs::remove_file(Path::new(&r).join("gone")).unwrap();
    let d = t.diff(&r, json!({"kind": "unstaged"}), "gone");
    assert_eq!(d["deleted"], true);
    t.lines(&r, &d, "stage", |_, s| s == "2");
    assert_eq!(t.git(&r, &["show", ":gone"]), "1\n3\n");

    // CRLF survives.
    t.commit(&r, "crlf", "a\r\nb\r\nc\r\n", "crlf");
    t.write(&r, "crlf", "a\r\nX\r\nc\r\nd\r\n");
    let d = t.diff(&r, json!({"kind": "unstaged"}), "crlf");
    t.lines(&r, &d, "stage", |_, s| s.starts_with('d'));
    assert_eq!(t.git(&r, &["show", ":crlf"]), "a\r\nb\r\nc\r\nd\r\n");

    // Bytes we cannot round-trip are refused rather than corrupted.
    std::fs::write(Path::new(&r).join("latin"), b"caf\xe9\n").unwrap();
    let d = t.diff(&r, json!({"kind": "untracked"}), "latin");
    assert!(t.app.call("apply_lines", &json!({"path": r, "diff": d, "picked": [[0, 0]], "mode": "stage"})).is_err());
}

#[test]
fn branches_merge_and_conflicts() {
    let t = T::new();
    let r = t.repo("a");
    t.commit(&r, "f", "base\n", "base");
    t.run(&r, json!({"do": "branch-create", "name": "feature/x", "start": null, "checkout": true}));
    t.commit(&r, "f", "theirs\n", "on feature");
    t.run(&r, json!({"do": "checkout", "target": "main", "kind": "branch"}));
    assert_eq!(t.err(&r, json!({"do": "branch-delete", "name": "feature/x", "force": false})), "unmerged");
    t.commit(&r, "f", "ours\n", "on main");
    assert_eq!(t.err(&r, json!({"do": "merge", "target": "feature/x", "mode": "default"})), "conflict");
    let s = t.snap(&r);
    assert_eq!(s["operation"]["kind"], "merge");
    assert_eq!(s["status"]["files"][0]["conflict"], "UU");
    let c = t.ok("conflict", json!({"path": r, "file": "f"}));
    assert!(c["content"].as_str().unwrap().contains("<<<<<<<"));
    t.run(&r, json!({"do": "resolve", "path": "f", "side": "theirs"}));
    assert_eq!(t.read(&r, "f"), "theirs\n");
    t.run(&r, json!({"do": "continue"}));
    assert!(t.snap(&r)["operation"].is_null());
    assert_eq!(t.git(&r, &["rev-list", "--parents", "-n1", "HEAD"]).split_whitespace().count(), 3);
    t.run(&r, json!({"do": "branch-delete", "name": "feature/x", "force": false}));

    // Deleted on one side, and abort.
    t.run(&r, json!({"do": "branch-create", "name": "del", "start": null, "checkout": true}));
    std::fs::remove_file(Path::new(&r).join("f")).unwrap();
    t.run(&r, json!({"do": "stage-all"}));
    t.run(&r, json!({"do": "commit", "message": "delete"}));
    t.run(&r, json!({"do": "checkout", "target": "main", "kind": "branch"}));
    t.commit(&r, "f", "changed\n", "change");
    assert_eq!(t.err(&r, json!({"do": "rebase", "onto": "del"})), "conflict");
    assert_eq!(t.snap(&r)["operation"]["kind"], "rebase");
    t.run(&r, json!({"do": "abort"}));
    assert_eq!(t.err(&r, json!({"do": "merge", "target": "del", "mode": "default"})), "conflict");
    t.run(&r, json!({"do": "resolve", "path": "f", "side": "theirs"}));
    assert!(!Path::new(&r).join("f").exists());
    t.run(&r, json!({"do": "continue"}));
    assert!(t.snap(&r)["operation"].is_null());
}

#[test]
fn hiding_and_isolating_branches() {
    let t = T::new();
    let r = t.repo("a");
    t.commit(&r, "f", "1\n", "one");
    t.run(&r, json!({"do": "branch-create", "name": "x/y", "start": null, "checkout": true}));
    t.commit(&r, "f", "2\n", "two");
    t.run(&r, json!({"do": "checkout", "target": "main", "kind": "branch"}));
    let n = |q: Value| t.ok("log", json!({"path": r, "query": q}))["commits"].as_array().unwrap().len();
    assert_eq!(n(json!({"limit": 9})), 2);
    assert_eq!(n(json!({"limit": 9, "hidden": ["refs/heads/x/y"]})), 1);
    assert_eq!(n(json!({"limit": 9, "only": ["refs/heads/main"]})), 1);
    assert_eq!(t.ok("log", json!({"path": r, "query": {"limit": 1}}))["more"], true);
}

#[test]
fn switching_carries_work_along() {
    let t = T::new();
    let r = t.repo("a");
    t.commit(&r, "f", "1\n", "one");
    t.run(&r, json!({"do": "branch-create", "name": "b", "start": null, "checkout": true}));
    t.commit(&r, "f", "2\n", "two");
    t.write(&r, "f", "dirty\n");
    assert_eq!(t.err(&r, json!({"do": "checkout", "target": "main", "kind": "branch"})), "dirty");
    assert_eq!(t.read(&r, "f"), "dirty\n");
    t.write(&r, "f", "2\n");
    t.write(&r, "note", "keep me\n");
    t.run(&r, json!({"do": "checkout", "target": "main", "kind": "branch", "stash": true}));
    assert_eq!(t.read(&r, "note"), "keep me\n");
    assert_eq!(t.snap(&r)["stashes"].as_array().unwrap().len(), 0);
    // A failed switch must give the work back.
    assert!(t.app.call("run", &json!({"path": r, "action": {"do": "checkout", "target": "nope", "kind": "branch", "stash": true}})).is_err());
    assert_eq!(t.read(&r, "note"), "keep me\n");
}

#[test]
fn interactive_rebase() {
    let t = T::new();
    let r = t.repo("a");
    let base = t.commit(&r, "f0", "0\n", "c0");
    let c: Vec<String> = (1..=5).map(|i| t.commit(&r, &format!("f{i}"), "x\n", &format!("c{i}"))).collect();
    let item = |i: usize, a: &str, m: Option<&str>| json!({"sha": c[i], "action": a, "message": m});
    t.run(&r, json!({"do": "rebase-interactive", "base": base, "todo": [
        item(1, "pick", None), item(0, "reword", Some("it's \"new\"\n\nbody")), item(2, "squash", Some("joined")), item(3, "drop", None), item(4, "fixup", None)
    ]}));
    assert_eq!(t.subjects(&r), ["joined", "c2", "c0"]);
    assert!(!Path::new(&r).join("f4").exists());
    assert!(Path::new(&r).join("f5").exists());
    assert!(t.app.call("run", &json!({"path": r, "action": {"do": "rebase-interactive", "base": base, "todo": [item(0, "squash", None)]}})).is_err());
}

#[test]
fn stashes_show_as_one_node() {
    let t = T::new();
    let r = t.repo("a");
    let base = t.commit(&r, "f", "1\n", "one");
    t.write(&r, "f", "2\n");
    t.write(&r, "u", "u\n");
    t.run(&r, json!({"do": "stash-push", "message": "wip", "untracked": true}));
    let s = t.snap(&r);
    assert_eq!(s["status"]["files"].as_array().unwrap().len(), 0);
    let sha = s["stashes"][0]["sha"].as_str().unwrap().to_string();
    let log = t.ok("log", json!({"path": r, "query": {"limit": 50}}));
    let c = log["commits"].as_array().unwrap();
    assert_eq!(c.len(), 2, "{c:?}");
    assert_eq!((c[0]["stash"].as_u64(), c[0]["parents"][0].as_str()), (Some(0), Some(base.as_str())));
    t.run(&r, json!({"do": "stash-apply", "sha": sha, "pop": true}));
    assert_eq!((t.read(&r, "f").as_str(), t.read(&r, "u").as_str()), ("2\n", "u\n"));
    assert_eq!(t.snap(&r)["stashes"].as_array().unwrap().len(), 0);
}

#[test]
fn remotes_push_pull_tags() {
    let t = T::new();
    let r = t.repo("a");
    t.commit(&r, "f", "1\n", "one");
    let bare = t.p("bare.git");
    std::fs::create_dir(&bare).unwrap();
    t.git(&bare, &["init", "--bare", "-b", "main"]);
    t.run(&r, json!({"do": "remote-add", "name": "origin", "url": bare}));
    assert_eq!(t.err(&r, json!({"do": "push"})), "no-upstream");
    t.run(&r, json!({"do": "push", "remote": "origin", "branch": "main", "upstream": true}));
    let b = t.ok("clone", json!({"parent": t.p(""), "url": bare, "name": "b"})).as_str().unwrap().to_string();
    t.run(&b, json!({"do": "config-set", "key": "user.email", "value": "b@example.com"}));
    t.run(&b, json!({"do": "config-set", "key": "user.name", "value": "B"}));
    t.commit(&b, "g", "1\n", "from b");
    t.run(&b, json!({"do": "push"}));
    t.run(&r, json!({"do": "fetch", "prune": true}));
    let s = t.snap(&r);
    assert_eq!((s["branches"][0]["behind"].as_u64(), s["branches"][0]["upstream"].as_str()), (Some(1), Some("origin/main")));
    assert_eq!((s["remoteBranches"][0]["remote"].as_str(), s["remoteBranches"][0]["name"].as_str()), (Some("origin"), Some("main")));
    // Diverge, get rejected, reconcile.
    t.commit(&r, "h", "1\n", "from a");
    assert_eq!(t.err(&r, json!({"do": "push"})), "rejected");
    assert_eq!(t.err(&r, json!({"do": "pull", "mode": "ff-only"})), "diverged");
    t.run(&r, json!({"do": "pull", "mode": "rebase"}));
    assert_eq!(t.subjects(&r), ["from a", "from b", "one"]);
    t.run(&r, json!({"do": "push"}));
    t.run(&r, json!({"do": "tag-create", "name": "v1", "target": "HEAD", "message": "Release\n\nnotes"}));
    t.run(&r, json!({"do": "tag-push", "remote": "origin", "name": "v1"}));
    let s = t.snap(&r);
    assert_eq!((s["tags"][0]["annotated"].as_bool(), &s["tags"][0]["sha"]), (Some(true), &s["status"]["head"]["sha"]));
    t.run(&r, json!({"do": "tag-delete-remote", "remote": "origin", "name": "v1"}));
    // Remote checkout creates a tracking branch, and an idle branch can move forward.
    t.run(&b, json!({"do": "branch-create", "name": "topic/z", "start": null, "checkout": true}));
    t.run(&b, json!({"do": "push", "remote": "origin", "branch": "topic/z", "upstream": true}));
    t.run(&b, json!({"do": "fetch"}));
    t.run(&b, json!({"do": "fast-forward", "branch": "main", "upstream": "origin/main"}));
    assert_eq!(t.git(&b, &["rev-parse", "main"]), t.git(&b, &["rev-parse", "origin/main"]));
    t.run(&r, json!({"do": "fetch"}));
    t.run(&r, json!({"do": "checkout", "target": "origin/topic/z", "kind": "remote"}));
    assert_eq!(t.snap(&r)["status"]["upstream"], "origin/topic/z");
    t.run(&b, json!({"do": "remote-branch-delete", "remote": "origin", "name": "topic/z"}));
    t.run(&r, json!({"do": "fetch", "prune": true}));
    assert!(t.snap(&r)["branches"].as_array().unwrap().iter().any(|b| b["name"] == "topic/z" && b["gone"] == true));
}

#[test]
fn history_views() {
    let t = T::new();
    let r = t.repo("a");
    let a = t.commit(&r, "old name.txt", "1\n2\n3\n4\n5\n", "first Ünlü");
    let d = t.ok("commit", json!({"path": r, "sha": a}));
    assert_eq!((d["files"][0]["status"].as_str(), d["files"][0]["added"].as_u64()), (Some("A"), Some(5)));
    t.git(&r, &["mv", "old name.txt", "new name.txt"]);
    let b = t.commit(&r, "new name.txt", "1\n2\n3\n4\nfive\n", "rename");
    let d = t.ok("commit", json!({"path": r, "sha": b}));
    let f = &d["files"][0];
    assert_eq!((f["status"].as_str(), f["oldPath"].as_str(), f["added"].as_u64(), f["removed"].as_u64()), (Some("R"), Some("old name.txt"), Some(1), Some(1)));
    let x = t.ok("diff", json!({"path": r, "source": {"kind": "commit", "sha": b}, "file": "new name.txt", "old": "old name.txt"}));
    assert_eq!(x["hunks"][0]["lines"].as_array().unwrap().iter().filter(|l| l["t"] != " ").count(), 2);
    assert_eq!(t.ok("file_log", json!({"path": r, "file": "new name.txt"})).as_array().unwrap().len(), 2);
    let bl = t.ok("blame", json!({"path": r, "file": "new name.txt"}));
    assert_eq!((bl[0]["sha"].as_str(), bl[4]["sha"].as_str(), bl[4]["line"].as_u64()), (Some(a.as_str()), Some(b.as_str()), Some(5)));
    let find = |q: &str| t.ok("search", json!({"path": r, "query": q})).as_array().unwrap().len();
    assert_eq!((find("RENAME"), find("author:tess"), find("file:NEW"), find("code:five"), find(&a[..8]), find("[x")), (1, 2, 1, 1, 1, 0));
    assert_eq!(t.ok("reflog", json!({"path": r}))[0]["selector"], "HEAD@{0}");
    let c = t.ok("compare", json!({"path": r, "a": a, "b": b}));
    assert_eq!((c["ahead"].as_array().unwrap().len(), c["behind"].as_array().unwrap().len()), (1, 0));
}

#[test]
fn cherry_pick_revert_bisect_worktree_patch() {
    let t = T::new();
    let r = t.repo("a");
    let base = t.commit(&r, "f", "1\n", "one");
    t.run(&r, json!({"do": "branch-create", "name": "b", "start": null, "checkout": true}));
    let pick = t.commit(&r, "g", "g\n", "picked");
    let patch = t.p("x.patch");
    t.run(&r, json!({"do": "patch-save", "sha": pick, "dest": patch}));
    t.run(&r, json!({"do": "checkout", "target": "main", "kind": "branch"}));
    t.run(&r, json!({"do": "cherry-pick", "shas": [pick]}));
    t.run(&r, json!({"do": "revert", "sha": "HEAD"}));
    assert!(!Path::new(&r).join("g").exists());
    t.run(&r, json!({"do": "patch-apply", "file": patch}));
    assert_eq!(t.subjects(&r).len(), 4);
    t.run(&r, json!({"do": "bisect", "action": "start", "bad": "HEAD", "good": base}));
    assert_eq!(t.snap(&r)["operation"]["kind"], "bisect");
    t.run(&r, json!({"do": "bisect", "action": "good"}));
    t.run(&r, json!({"do": "abort"}));
    assert_eq!(t.snap(&r)["status"]["head"]["branch"], "main");
    let wt = t.p("wt");
    t.run(&r, json!({"do": "worktree-add", "path": wt, "branch": "w", "create": true}));
    assert_eq!(t.snap(&r)["worktrees"].as_array().unwrap().len(), 2);
    assert_eq!(t.snap(&wt)["worktrees"][1]["current"], true);
    t.run(&r, json!({"do": "worktree-remove", "path": wt, "force": false}));
}

#[test]
fn folder_with_several_repos() {
    let t = T::new();
    let root = t.p("proje");
    for n in ["api", "web", "libs/ortak"] {
        std::fs::create_dir_all(Path::new(&root).join(n)).unwrap();
        let r = t.repo(&format!("proje/{n}"));
        t.commit(&r, "f", "1\n", "one");
    }
    t.write(&root, "docs/readme.md", "x");
    t.write(&root, "node_modules/pkg/.git/HEAD", "ref: x");
    t.write(&root, "api/src/new.rs", "x");
    let tree = t.ok("scan", json!({ "path": root }));
    let names: Vec<_> = tree["children"].as_array().unwrap().iter().map(|c| (c["name"].as_str().unwrap(), c["repo"].as_bool().unwrap())).collect();
    assert_eq!(names, [("api", true), ("libs", false), ("web", true)]);
    assert_eq!(tree["children"][1]["children"][0]["repo"], true);
    let l = t.ok("list", json!({ "path": root }));
    assert!(l["repo"].is_null());
    assert_eq!(l["items"].as_array().unwrap().iter().filter(|i| i["repo"] == true).count(), 2);
    let l = t.ok("list", json!({ "path": Path::new(&root).join("api") }));
    assert!(l["items"].as_array().unwrap().iter().any(|i| i["name"] == "src" && i["state"].is_string()));
    let s = t.ok("summaries", json!({ "paths": [Path::new(&root).join("api"), Path::new(&root).join("web"), "/nope"] }));
    assert_eq!((s[0]["changes"].as_u64(), s[1]["changes"].as_u64(), s[1]["branch"].as_str()), (Some(1), Some(0), Some("main")));
    assert!(s[2]["error"].is_string());
}

#[test]
fn workspace_identity_applies_unless_the_repo_has_its_own() {
    let t = T::new();
    let r = t.p("r");
    t.ok("init", json!({ "path": r }));
    t.ok("save_config", json!({"config": {"active": "w", "settings": {"theme": "dark"}, "workspaces": [
        {"id": "w", "name": "Şirket", "color": "", "identity": {"name": "Work Me", "email": "me@work.example"}, "entries": [{"path": r, "kind": "folder"}]}
    ]}}));
    let go = |p: &str| {
        t.ok("run", json!({"path": p, "ws": "w", "action": {"do": "commit", "message": "m", "allowEmpty": true}}));
        t.git(p, &["log", "-1", "--format=%an <%ae>"]).trim().to_string()
    };
    assert_eq!(go(&r), "Work Me <me@work.example>");
    assert_eq!(go(&t.repo("own")), "Tess <t@example.com>");
    // Survives a restart.
    let again = App::new(Some(t.dir.path().join("cfg")));
    assert_eq!(again.call("config", &json!({})).unwrap()["workspaces"][0]["name"], "Şirket");
}

#[test]
fn signature_moves_only_on_change() {
    let t = T::new();
    let r = t.repo("a");
    t.commit(&r, "f", "1\n", "one");
    let sig = || t.ok("signature", json!({ "path": r }));
    let a = sig();
    assert_eq!(a, sig());
    t.write(&r, "f", "changed\n");
    let b = sig();
    assert_ne!(a, b);
    t.write(&r, "f", "changed again\n");
    assert_ne!(b, sig());
}

#[test]
fn hostile_input_is_refused() {
    let t = T::new();
    let r = t.repo("a");
    t.commit(&r, "f", "1\n", "one");
    t.write(&t.p(""), "outside", "x");
    for a in [
        json!({"do": "merge", "target": "--upload-pack=x", "mode": "default"}),
        json!({"do": "discard", "tracked": [], "untracked": ["../outside"]}),
        json!({"do": "resolve", "path": "../outside", "content": "y"}),
    ] {
        t.err(&r, a);
    }
    assert_eq!(t.read(&t.p(""), "outside"), "x");
    assert!(t.app.call("open_url", &json!({"url": "file:///etc/passwd"})).is_err());
}
