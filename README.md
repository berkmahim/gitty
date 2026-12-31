# Gitty

A desktop Git client for macOS, Linux and Windows, built with Rust and Tauri. [Türkçe](README.tr.md)

![Commit graph](docs/graph.jpg)

Two things set it apart:

- **Workspaces.** Keep company and personal repositories apart. Each workspace has its own repository list, commit name and email, and GitHub account.
- **Folders, not only repositories.** Open a plain folder and Gitty finds every repository below it, shows branch and change counts for each, and lets you browse the files like a file explorer. Fetch, pull or push all of them at once.

![A folder holding four repositories](docs/folder.jpg)

## Features

- Commit graph with branches, remotes, tags, stashes and authors. The branch you are on is always the yellow line on the left.
- Stage whole files, hunks or single lines. Side-by-side and unified diffs, image diffs, syntax highlighting.
- Commit, amend, sign-off, undo and redo.
- Fetch, pull (merge, rebase, fast-forward only), push, force push with lease, publish to GitHub.
- Branches: create, switch, rename, delete, merge, rebase, compare, set upstream, hide or isolate in the graph. Drag one branch onto another to combine them.
- Interactive rebase: reorder, reword, squash, fixup, drop.
- Cherry-pick, revert, reset, bisect, reflog, patches.
- Conflict resolution inside the app.
- Tags, stashes, remotes, worktrees, submodules, Git LFS.
- GitHub pull requests: list, open, read diffs and checks, comment, review, merge, check out.
- File history, blame, and search by message, author, SHA, `file:` or `code:`.
- A log of the git commands Gitty ran to change your repositories.
- Turkish and English, dark and light.

![Staging single lines from a diff](docs/diff.jpg)

## Install

Download the file for your system from [Releases](https://github.com/berkmahim/gitty/releases). You need [Git](https://git-scm.com); pull requests also need the [GitHub CLI](https://cli.github.com), signed in with `gh auth login`.

The builds are not signed with a paid certificate:

- **macOS** blocks the first launch. Open System Settings, Privacy & Security, and choose Open Anyway.
- **Windows** SmartScreen may warn. Choose More info, then Run anyway.

## Shortcuts

| Key | Action |
| --- | --- |
| ⌘/Ctrl K | Jump to a repository, branch, tag or command |
| ⌘/Ctrl O | Add a repository or folder |
| ⌘/Ctrl F | Search commits |
| ⌘/Ctrl Enter | Commit |
| ⌘/Ctrl Shift L, Shift P | Pull, push |
| ⌘/Ctrl Z, Shift Z | Undo, redo |
| W | Show uncommitted changes |

## Build from source

You need Rust, Node 22 or later, and the [Tauri prerequisites](https://tauri.app/start/prerequisites/).

```bash
npm install
npm run tauri build
```

For development, `npm run app` starts the desktop app with live reload. To work on the interface in a browser instead, run `npm run bridge` and `npm run dev` side by side.

```bash
cargo test -p gitty-core   # the git engine, against real repositories
npm test                   # graph layout, diff highlighting, conflict parsing
npm run check              # types
```

`core` is the Git engine and knows nothing about the interface. It runs your installed `git`, so credentials, hooks, signing and LFS keep working. `src-tauri` is a thin desktop shell, and `src` is the Svelte interface.

## Privacy

Gitty has no server, account or telemetry. It contacts only your Git remotes and, for GitHub repositories, GitHub itself for pull requests and profile pictures (which can be turned off).
