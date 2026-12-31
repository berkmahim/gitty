export type Head = { branch: string | null; sha: string | null }
export type FileStatus = { path: string; oldPath: string | null; index: string; work: string; conflict: string | null; submodule: boolean }
export type Status = { head: Head; upstream: string | null; ahead: number; behind: number; files: FileStatus[]; truncated: boolean }
export type Branch = { name: string; sha: string; upstream: string | null; ahead: number; behind: number; gone: boolean; current: boolean; date: number; subject: string; worktree: string | null }
export type RemoteBranch = { remote: string; name: string; sha: string; date: number }
export type Tag = { name: string; sha: string; annotated: boolean; date: number; subject: string }
export type Remote = { name: string; url: string; pushUrl: string | null }
export type Stash = { index: number; sha: string; parent: string; message: string; date: number }
export type Worktree = { path: string; sha: string | null; branch: string | null; main: boolean; current: boolean; locked: boolean; prunable: boolean }
export type Submodule = { path: string; sha: string; state: string }
export type Operation = { kind: string; step: number | null; total: number | null; branch: string | null; onto: string | null; message: string | null }
export type Snapshot = {
  path: string; name: string; status: Status; branches: Branch[]; remoteBranches: RemoteBranch[]; tags: Tag[]; remotes: Remote[]
  stashes: Stash[]; worktrees: Worktree[]; submodules: Submodule[]; operation: Operation | null; lfs: boolean; signature: string
}
export type Commit = { sha: string; parents: string[]; author: string; email: string; date: number; committer: string; commitDate: number; subject: string; stash?: number }
export type ChangedFile = { path: string; oldPath: string | null; status: string; added: number | null; removed: number | null }
export type CommitDetail = {
  sha: string; parents: string[]; author: string; email: string; date: number; committer: string; committerEmail: string; commitDate: number
  message: string; signature: string; signer: string; files: ChangedFile[]; branches: string[]
}
export type Line = { t: ' ' | '+' | '-'; text: string; old: number | null; new: number | null; noEol: boolean }
export type Hunk = { header: string; oldStart: number; newStart: number; lines: Line[] }
export type FileDiff = {
  path: string; oldPath: string | null; added: boolean; deleted: boolean; mode: string | null; binary: boolean; partial: boolean
  hunks: Hunk[]; oldImage: string | null; newImage: string | null
}
export type Source =
  | { kind: 'unstaged' | 'staged' | 'untracked' }
  | { kind: 'commit' | 'against'; sha: string }
  | { kind: 'range'; a: string; b: string }
export type Node = { name: string; path: string; repo: boolean; children: Node[] }
export type Summary = {
  path: string; branch: string | null; sha: string | null; upstream: string | null; ahead: number; behind: number; changes: number; conflicts: number
  lastSubject: string | null; lastAuthor: string | null; lastDate: number | null; remote: string | null; error: string | null
}
export type Item = { name: string; path: string; dir: boolean; repo: boolean; link: boolean; size: number; modified: number; state: string | null }
export type Listing = { path: string; parent: string | null; repo: string | null; items: Item[] }
export type Preview = { kind: 'text'; text: string; truncated: boolean } | { kind: 'image'; url: string } | { kind: 'binary'; size: number }
export type BlameLine = { sha: string; author: string; date: number; summary: string; line: number; text: string }
export type Reflog = { sha: string; selector: string; action: string; date: number; subject: string }
export type LogEntry = { id: number; time: number; dir: string; command: string; ok: boolean; ms: number; output: string }

export type Entry = { path: string; kind: 'repo' | 'folder' }
export type Workspace = { id: string; name: string; color: string; identity: { name: string; email: string } | null; githubUser: string | null; entries: Entry[] }
export type Settings = {
  theme: 'dark' | 'light' | 'system'; lang: 'tr' | 'en'; pull: 'merge' | 'rebase' | 'ff-only'; fetchMin: number; editor: string
  split: boolean; ignoreWs: boolean; avatars: boolean; sideW: number; panelW: number; treeH: number; zoom: number
  hidden: Record<string, string[]>; closed: string[]; open: string[]; last: Record<string, { kind: 'repo' | 'folder'; path: string }>
}
export type Config = { workspaces: Workspace[]; active: string; settings: Settings }

export type Check = { __typename: string; name?: string; context?: string; status?: string; conclusion?: string; state?: string; detailsUrl?: string; targetUrl?: string }
export type Pull = {
  number: number; title: string; author: { login: string }; headRefName: string; baseRefName: string; state: 'OPEN' | 'CLOSED' | 'MERGED'; isDraft: boolean
  updatedAt: string; createdAt: string; reviewDecision: string; statusCheckRollup: Check[] | null; labels: { name: string; color: string }[]; url: string; isCrossRepository: boolean
}
export type PullDetail = Pull & {
  body: string; additions: number; deletions: number; changedFiles: number; mergeable: string; mergeStateStatus: string
  comments: { author: { login: string }; body: string; createdAt: string }[]
  reviews: { author: { login: string }; body: string; state: string; submittedAt: string }[]
  commits: { oid: string; messageHeadline: string; authoredDate: string; authors: { name: string; login: string }[] }[]
}

export type Action = { do: string; [k: string]: unknown }
export type Outcome = { before: Head; after: Head; output: string }
