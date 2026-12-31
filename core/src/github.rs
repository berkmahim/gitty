//! Pull requests through the GitHub CLI, which already knows the user's accounts.

use crate::diff::{self, FileDiff};
use crate::git::{arg, Error, Git, Result};
use crate::repo;
use serde::Deserialize;
use serde_json::Value;

/// `host/owner/name` from an HTTPS, SSH or scp-style remote URL.
pub fn slug(url: &str) -> Option<String> {
    let u = url.trim().trim_end_matches('/').trim_end_matches(".git");
    let rest = match u.split_once("://") {
        Some((scheme, r)) => {
            if scheme == "file" {
                return None;
            }
            r.to_string()
        }
        // scp style: git@host:owner/name. A lone letter is a Windows drive.
        None => {
            let (h, p) = u.split_once(':')?;
            if h.len() < 2 || h.contains('/') {
                return None;
            }
            format!("{h}/{p}")
        }
    };
    let rest = rest.rsplit_once('@').map(|(_, r)| r.to_string()).unwrap_or(rest);
    let mut p = rest.split('/');
    let host = p.next()?.split(':').next()?.to_string();
    let (owner, name) = (p.next()?, p.next()?);
    (p.next().is_none() && host.contains('.') && !owner.is_empty() && !name.is_empty()).then(|| format!("{host}/{owner}/{name}"))
}

/// Where pull requests live: `upstream` for a fork, otherwise `origin`, otherwise the first remote.
pub fn base_repo(g: &Git) -> Result<String> {
    let r = repo::remotes(g);
    ["upstream", "origin"]
        .iter()
        .filter_map(|n| r.iter().find(|x| x.name == *n))
        .chain(r.iter())
        .find_map(|x| slug(&x.url))
        .ok_or_else(|| Error::kind("no-remote", "This repository has no GitHub remote."))
}

const LIST: &str = "number,title,author,headRefName,baseRefName,state,isDraft,updatedAt,createdAt,reviewDecision,statusCheckRollup,labels,headRepositoryOwner,url,isCrossRepository";
const VIEW: &str = "number,title,author,headRefName,baseRefName,state,isDraft,updatedAt,createdAt,reviewDecision,statusCheckRollup,labels,headRepositoryOwner,url,isCrossRepository,body,comments,reviews,commits,additions,deletions,changedFiles,mergeable,mergeStateStatus,assignees,reviewRequests,mergedAt,mergedBy";

#[derive(Deserialize, Debug)]
#[serde(rename_all = "kebab-case", rename_all_fields = "camelCase", tag = "do")]
pub enum Pr {
    List { state: String },
    View { number: u64 },
    Diff { number: u64 },
    Create { title: String, body: String, base: String, head: String, draft: bool },
    Checkout { number: u64 },
    Merge { number: u64, method: String, delete_branch: bool },
    Close { number: u64 },
    Reopen { number: u64 },
    Ready { number: u64, draft: bool },
    Review { number: u64, verdict: String, body: String },
    Comment { number: u64, body: String },
    Edit { number: u64, title: String, body: String },
}

pub fn pr(g: &Git, p: Pr) -> Result<Value> {
    let base = base_repo(g)?;
    let r = base.as_str();
    let loud = Git { loud: true, ..g.clone() };
    let id = |n: u64| n.to_string();
    let text = |s: String| Value::String(s.trim().to_string());
    Ok(match p {
        Pr::List { state } => serde_json::from_str(&g.gh(&["pr", "list", "-R", r, "--state", arg(&state)?, "--limit", "100", "--json", LIST])?)?,
        Pr::View { number } => serde_json::from_str(&g.gh(&["pr", "view", &id(number), "-R", r, "--json", VIEW])?)?,
        Pr::Diff { number } => {
            let files: Vec<FileDiff> = diff::parse(g.gh(&["pr", "diff", &id(number), "-R", r, "--color", "never"])?.as_bytes());
            serde_json::to_value(files)?
        }
        Pr::Create { title, body, base, head, draft } => {
            // A branch pushed to a fork needs the fork owner in front.
            let origin = repo::remotes(g).iter().find(|x| x.name == "origin").and_then(|x| slug(&x.url));
            let head = match origin {
                Some(o) if o != r => format!("{}:{head}", o.split('/').nth(1).unwrap_or("")),
                _ => head,
            };
            let (t, b, ba, h) = (format!("--title={title}"), format!("--body={body}"), format!("--base={base}"), format!("--head={head}"));
            let mut a = vec!["pr", "create", "-R", r, &t, &b, &ba, &h];
            if draft {
                a.push("--draft");
            }
            text(loud.gh(&a)?)
        }
        Pr::Checkout { number } => text(loud.gh(&["pr", "checkout", &id(number), "-R", r])?),
        Pr::Merge { number, method, delete_branch } => {
            let m = match method.as_str() {
                "squash" => "--squash",
                "rebase" => "--rebase",
                _ => "--merge",
            };
            let out = loud.gh(&["pr", "merge", &id(number), "-R", r, m])?;
            if delete_branch {
                let v: Value = serde_json::from_str(&g.gh(&["pr", "view", &id(number), "-R", r, "--json", "headRefName,isCrossRepository"])?)?;
                if let (Some(b), Some(false)) = (v["headRefName"].as_str(), v["isCrossRepository"].as_bool()) {
                    let (host, path) = r.split_once('/').unwrap_or(("github.com", r));
                    let _ = loud.gh(&["api", "--hostname", host, "-X", "DELETE", &format!("repos/{path}/git/refs/heads/{b}")]);
                }
            }
            text(out)
        }
        Pr::Close { number } => text(loud.gh(&["pr", "close", &id(number), "-R", r])?),
        Pr::Reopen { number } => text(loud.gh(&["pr", "reopen", &id(number), "-R", r])?),
        Pr::Ready { number, draft } => {
            let n = id(number);
            let mut a = vec!["pr", "ready", &n, "-R", r];
            if draft {
                a.push("--undo");
            }
            text(loud.gh(&a)?)
        }
        Pr::Review { number, verdict, body } => {
            let v = match verdict.as_str() {
                "approve" => "--approve",
                "request-changes" => "--request-changes",
                _ => "--comment",
            };
            let (n, b) = (id(number), format!("--body={body}"));
            let mut a = vec!["pr", "review", &n, "-R", r, v];
            if !body.trim().is_empty() {
                a.push(&b);
            }
            text(loud.gh(&a)?)
        }
        Pr::Comment { number, body } => text(loud.gh(&["pr", "comment", &id(number), "-R", r, &format!("--body={body}")])?),
        Pr::Edit { number, title, body } => text(loud.gh(&["pr", "edit", &id(number), "-R", r, &format!("--title={title}"), &format!("--body={body}")])?),
    })
}

/// Logins that `gh` is signed in to.
pub fn accounts(g: &Git) -> Result<Vec<Value>> {
    let v: Value = serde_json::from_str(&g.gh(&["auth", "status", "--json", "hosts"])?)?;
    let mut out = vec![];
    if let Some(hosts) = v["hosts"].as_object() {
        for (host, list) in hosts {
            for a in list.as_array().into_iter().flatten() {
                out.push(serde_json::json!({ "host": host, "login": a["login"], "active": a["active"] }));
            }
        }
    }
    Ok(out)
}

pub fn token(g: &Git, user: &str) -> Option<String> {
    g.gh(&["auth", "token", "--user", arg(user).ok()?]).ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

/// Repositories the account can clone.
pub fn repos(g: &Git) -> Result<Value> {
    let out = g.gh(&["api", "user/repos?per_page=100&sort=pushed", "--jq", "[.[]|{name:.full_name,url:.clone_url,private:.private,description:.description,pushed:.pushed_at}]"])?;
    Ok(serde_json::from_str(&out)?)
}

pub fn publish(g: &Git, name: &str, private: bool, description: &str) -> Result<String> {
    let g = Git { loud: true, ..g.clone() };
    let d = format!("--description={description}");
    let has_commit = g.maybe(&["rev-parse", "-q", "--verify", "HEAD"]).is_some();
    let mut a = vec!["repo", "create", arg(name)?, if private { "--private" } else { "--public" }, "--source=.", "--remote=origin"];
    if !description.trim().is_empty() {
        a.push(&d);
    }
    if has_commit {
        a.push("--push");
    }
    Ok(g.gh(&a)?.trim().to_string())
}

/// Author email to avatar URL, read from the repository's own commit list on GitHub.
pub fn avatars(g: &Git) -> Result<Value> {
    let r = base_repo(g)?;
    let (host, path) = r.split_once('/').unwrap_or(("github.com", &r));
    let out = g.gh(&["api", "--hostname", host, &format!("repos/{path}/commits?per_page=100"), "--jq", "[.[]|select(.author!=null)|{key:.commit.author.email,value:.author.avatar_url}]|from_entries"])?;
    Ok(serde_json::from_str(&out)?)
}

#[cfg(test)]
mod tests {
    use super::slug;
    #[test]
    fn slugs() {
        let ok = Some("github.com/a/b".to_string());
        for u in ["https://github.com/a/b.git", "git@github.com:a/b.git", "ssh://git@github.com:22/a/b", "https://u:t@github.com/a/b/"] {
            assert_eq!(slug(u), ok, "{u}");
        }
        for u in ["/tmp/x", "C:\\x\\y", "file:///a/b", "../x"] {
            assert_eq!(slug(u), None, "{u}");
        }
    }
}
