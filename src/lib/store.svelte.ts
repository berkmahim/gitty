import { api, GitError, setWorkspace } from './api'
import { layout, type Layout } from './graph'
import type {
  Action, Commit, CommitDetail, Config, Entry, FileStatus, Head, Node, Outcome, PullDetail, Pull, Settings, Snapshot, Source, Summary, Workspace,
} from './types'

const defaults: Settings = {
  theme: 'dark', lang: navigator.language.startsWith('tr') ? 'tr' : 'en', pull: 'merge', fetchMin: 10, editor: 'code', split: false, ignoreWs: false,
  avatars: true, sideW: 268, panelW: 380, treeH: 300, zoom: 1, hidden: {}, closed: [], open: [], last: {},
}

export type Place = { kind: 'repo' | 'folder'; path: string }
export type Tab = 'graph' | 'files' | 'pulls' | 'reflog'
/** What covers the middle of the window instead of the graph. */
export type Center =
  | { kind: 'diff'; source: Source; file: string; old: string | null; list: { path: string; old: string | null; source: Source }[] }
  | { kind: 'conflict'; file: string }
  | { kind: 'file'; path: string; file: string; rev: string | null; mode: 'content' | 'blame' | 'history' }
  | null

type UndoEntry = { label: string; undo: Action; redo: Action; before: Head; after: Head }

class App {
  ready = $state(false)
  cfg = $state<Config>({ workspaces: [], active: '', settings: { ...defaults } })
  ws = $derived<Workspace | undefined>(this.cfg.workspaces.find((w) => w.id === this.cfg.active))
  lang = $derived(this.cfg.settings.lang)

  /** Scanned folders, keyed by entry path. null while scanning. */
  trees = $state.raw<Record<string, Node | { error: string } | null>>({})
  sums = $state.raw<Record<string, Summary>>({})

  place = $state<Place | null>(null)
  tab = $state<Tab>('graph')
  snap = $state.raw<Snapshot | null>(null)
  loadError = $state<string | null>(null)
  commits = $state.raw<Commit[]>([])
  more = $state(false)
  graph = $state.raw<Layout>({ rows: [], lanes: 0 })
  /** 'wip', a commit SHA, or nothing. */
  selected = $state<string | null>(null)
  /** Further commits picked with Cmd/Ctrl-click, oldest click first. */
  extra = $state<string[]>([])
  detail = $state.raw<CommitDetail | null>(null)
  center = $state<Center>(null)
  solo = $state<string[]>([])
  results = $state.raw<Commit[] | null>(null)
  query = $state('')
  avatars = $state.raw<Record<string, string>>({})

  pulls = $state.raw<Pull[] | null>(null)
  pullError = $state<GitError | null>(null)
  pullState = $state<'open' | 'closed' | 'merged' | 'all'>('open')
  pull = $state.raw<PullDetail | null>(null)

  busy = $state<{ label: string; op: string | null; text: string } | null>(null)
  undo = $state<Record<string, { back: UndoEntry[]; forward: UndoEntry[] }>>({})
  palette = $state(false)
  activity = $state(false)
  settings = $state<null | 'app' | 'workspace' | 'repo'>(null)
  /** Commit message drafts by repository. */
  drafts = $state<Record<string, { subject: string; body: string; amend: boolean }>>({})

  wip = $derived((this.snap?.status.files.length ?? 0) > 0 || !!this.snap?.operation)
  staged = $derived((this.snap?.status.files ?? []).filter((f) => f.index && !f.conflict))
  unstaged = $derived((this.snap?.status.files ?? []).filter((f) => f.work && !f.conflict))
  conflicts = $derived((this.snap?.status.files ?? []).filter((f) => f.conflict))
  branch = $derived(this.snap?.branches.find((b) => b.current) ?? null)
}
export const app = new App()

/** Turkish and English side by side, so a missing translation cannot happen. */
export const t = (tr: string, en: string) => (app.lang === 'tr' ? tr : en)

// ---------- Toasts, dialogs and menus ----------

export type Toast = { id: number; kind: 'ok' | 'error' | 'info'; title: string; detail?: string; action?: { label: string; run: () => void } }
export const toasts = $state<Toast[]>([])
let ids = 0
export function toast(kind: Toast['kind'], title: string, detail?: string, action?: Toast['action']) {
  const id = ++ids
  toasts.push({ id, kind, title, detail, action })
  if (toasts.length > 4) toasts.shift()
  setTimeout(() => dropToast(id), kind === 'error' ? 12000 : action ? 8000 : 3500)
}
export function dropToast(id: number) {
  const i = toasts.findIndex((x) => x.id === id)
  if (i >= 0) toasts.splice(i, 1)
}

export type Field = {
  key: string; label: string; type?: 'text' | 'area' | 'check' | 'select' | 'folder'
  value?: string | boolean; options?: { value: string; label: string }[]; placeholder?: string; hint?: string; optional?: boolean; when?: (v: Values) => boolean
}
export type Values = Record<string, any>
export type Ask = { title: string; body?: string; fields?: Field[]; confirm: string; danger?: boolean; alt?: { label: string; value: string } }
export const dialog = $state<{ now: (Ask & { done: (v: Values | null) => void }) | null }>({ now: null })
/** Resolves with the field values, or null when dismissed. `alt` marks the second button. */
export function ask(a: Ask): Promise<Values | null> {
  dialog.now?.done(null)
  return new Promise((resolve) => {
    dialog.now = {
      ...a,
      done: (v) => {
        dialog.now = null
        resolve(v)
      },
    }
  })
}

export type MenuItem = { label: string; run?: () => void; danger?: boolean; disabled?: boolean; sub?: MenuItem[]; hint?: string } | '-'
export const menu = $state<{ now: { x: number; y: number; items: MenuItem[] } | null }>({ now: null })
export function openMenu(e: MouseEvent, items: MenuItem[], anchor?: HTMLElement) {
  e.preventDefault()
  e.stopPropagation()
  const r = anchor?.getBoundingClientRect()
  menu.now = { x: r ? r.left : e.clientX, y: r ? r.bottom + 4 : e.clientY, items }
}

export const rebasing = $state<{ now: { base: string | null; commits: Commit[] } | null }>({ now: null })

// ---------- Configuration ----------

let saveTimer: ReturnType<typeof setTimeout> | undefined
export function save() {
  clearTimeout(saveTimer)
  saveTimer = setTimeout(() => api('save_config', { config: $state.snapshot(app.cfg) }).catch(fail), 250)
}
async function saveNow() {
  clearTimeout(saveTimer)
  await api('save_config', { config: $state.snapshot(app.cfg) })
}

export const WS_COLORS = ['#f2c230', '#2fb6a8', '#4c9dff', '#ff6f61', '#b07cff', '#6cc24a', '#ff9838', '#f271b5']

export async function start() {
  const c = await api<Config>('config')
  app.cfg = { ...c, settings: { ...defaults, ...(c.settings ?? {}) } }
  if (!app.cfg.workspaces.length) {
    const id = crypto.randomUUID()
    app.cfg.workspaces = [{ id, name: t('Kişisel', 'Personal'), color: WS_COLORS[0], identity: null, githubUser: null, entries: [] }]
    app.cfg.active = id
    await saveNow()
  }
  if (!app.ws) app.cfg.active = app.cfg.workspaces[0].id
  setWorkspace(app.cfg.active)
  app.ready = true
  await enterWorkspace()
}

export async function switchWorkspace(id: string) {
  if (id === app.cfg.active) return
  app.cfg.active = id
  setWorkspace(id)
  save()
  await enterWorkspace()
}

async function enterWorkspace() {
  const ws = app.ws!
  leavePlace()
  const last = app.cfg.settings.last[ws.id]
  void rescan()
  if (last && ws.entries.some((e) => last.path === e.path || last.path.startsWith(e.path))) await go(last)
}

export async function saveWorkspace(w: Workspace) {
  const i = app.cfg.workspaces.findIndex((x) => x.id === w.id)
  if (i < 0) app.cfg.workspaces.push(w)
  else app.cfg.workspaces[i] = w
  await saveNow()
}

export function reposOf(n: Node): string[] {
  return [...(n.repo ? [n.path] : []), ...n.children.flatMap(reposOf)]
}
export const isNode = (n: Node | { error: string } | null | undefined): n is Node => !!n && 'children' in n

/** Finds repositories below every folder of the workspace, then their branch and change counts. */
export async function rescan() {
  const ws = app.ws
  if (!ws) return
  await Promise.all(ws.entries.map((e) => scanEntry(e)))
}
export async function scanEntry(e: Entry) {
  if (e.kind === 'repo') return void refreshSums([e.path])
  if (!(e.path in app.trees)) app.trees = { ...app.trees, [e.path]: null }
  try {
    const n = await api<Node>('scan', { path: e.path })
    app.trees = { ...app.trees, [e.path]: n }
    await refreshSums(reposOf(n))
  } catch (x) {
    app.trees = { ...app.trees, [e.path]: { error: (x as Error).message } }
  }
}
export async function refreshSums(paths: string[]) {
  if (!paths.length) return
  const s = await api<Summary[]>('summaries', { paths })
  app.sums = { ...app.sums, ...Object.fromEntries(s.map((x) => [x.path, x])) }
}
export function workspaceRepos(): string[] {
  const all = (app.ws?.entries ?? []).flatMap((e) => {
    const n = app.trees[e.path]
    return e.kind === 'repo' ? [e.path] : isNode(n) ? reposOf(n) : []
  })
  return [...new Set(all)]
}

export async function addPath(path: string) {
  const ws = app.ws!
  try {
    const p = await api<{ path: string; repo: boolean }>('probe', { path: path.length > 1 ? path.replace(/[\\/]+$/, '') : path })
    const entry: Entry = { path: p.path, kind: p.repo ? 'repo' : 'folder' }
    if (!ws.entries.some((e) => e.path === p.path)) {
      ws.entries.push(entry)
      await saveNow()
    }
    void scanEntry(entry)
    await go(entry)
  } catch (e) {
    fail(e)
  }
}
export async function removeEntry(path: string) {
  const ws = app.ws!
  ws.entries = ws.entries.filter((e) => e.path !== path)
  if (app.place && (app.place.path === path || app.place.path.startsWith(path))) leavePlace()
  await saveNow()
}

// ---------- Navigation ----------

let visit = 0
function leavePlace() {
  visit++
  Object.assign(app, {
    place: null, snap: null, loadError: null, commits: [], graph: { rows: [], lanes: 0 }, more: false, selected: null, extra: [], detail: null, center: null,
    solo: [], results: null, query: '', pulls: null, pull: null, pullError: null, avatars: {}, tab: 'graph',
  })
  limit = PAGE
  refsKey = ''
}

export async function go(p: Place) {
  if (app.place?.path === p.path && app.place.kind === p.kind) return
  leavePlace()
  app.place = { ...p }
  app.cfg.settings.last[app.cfg.active] = { ...p }
  save()
  if (p.kind === 'folder') return
  const mine = visit
  await refresh()
  if (mine !== visit || !app.snap) return
  select(app.wip ? 'wip' : (app.snap.status.head.sha ?? null))
  if (app.cfg.settings.avatars && app.snap.remotes.some((r) => /github/i.test(r.url)))
    api<Record<string, string>>('avatars', { path: p.path }).then((a) => mine === visit && (app.avatars = a), () => {})
  if (app.cfg.settings.fetchMin > 0) void backgroundFetch()
}

const PAGE = 2000
let limit = PAGE
let refsKey = ''
let refreshing: Promise<void> | null = null
let again = false

/** Reloads the open repository. Calls made while one runs share a single follow-up. */
export function refresh(): Promise<void> {
  if (refreshing) {
    again = true
    return refreshing
  }
  refreshing = (async () => {
    do {
      again = false
      await load()
    } while (again)
  })().finally(() => (refreshing = null))
  return refreshing
}

async function load() {
  const path = app.place?.path
  if (!path || app.place?.kind !== 'repo') return
  const mine = visit
  try {
    const s = await api<Snapshot>('snapshot', { path })
    if (mine !== visit) {
      again = true
      return
    }
    app.snap = s
    app.loadError = null
    const hidden = app.cfg.settings.hidden[path] ?? []
    const key = JSON.stringify([
      s.status.head, s.branches.map((b) => b.name + b.sha), s.remoteBranches.map((b) => b.remote + b.name + b.sha), s.tags.map((x) => x.name + x.sha), s.stashes.map((x) => x.sha), app.solo, hidden, limit,
    ])
    if (key !== refsKey) {
      const page = await api<{ commits: Commit[]; more: boolean }>('log', { path, query: { limit, only: app.solo, hidden } })
      if (mine !== visit) {
        again = true
        return
      }
      refsKey = key
      app.commits = page.commits
      app.more = page.more
    }
    relayout()
    if (app.selected === 'wip' && !app.wip) select(s.status.head.sha)
    const f = app.center
    if (f?.kind === 'conflict' && !app.conflicts.some((c) => c.path === f.file)) app.center = null
    if (f?.kind === 'diff' && (f.source.kind === 'staged' || f.source.kind === 'unstaged' || f.source.kind === 'untracked')) followFile(f)
    void refreshSums([path])
  } catch (e) {
    if (mine === visit) app.loadError = (e as Error).message
  }
}

/** After staging, the open diff moves to wherever the file's changes are now. */
function followFile(f: Extract<Center, { kind: 'diff' }>) {
  const here = (k: string, x: FileStatus) => x.path === f.file && (k === 'staged' ? x.index : k === 'untracked' ? x.work === '?' : x.work && x.work !== '?')
  const all = app.snap!.status.files
  if (all.some((x) => here(f.source.kind, x))) return
  const kind = (['unstaged', 'untracked', 'staged'] as const).find((k) => all.some((x) => here(k, x)))
  app.center = kind ? { ...f, source: { kind } } : null
}

export const wipCommit = (): Commit => ({ sha: 'wip', parents: app.snap?.status.head.sha ? [app.snap.status.head.sha] : [], author: '', email: '', date: 0, committer: '', commitDate: 0, subject: '' })
export const rowsOf = () => (app.wip && !app.solo.length ? [wipCommit(), ...app.commits] : app.commits)
function relayout() {
  const rows = rowsOf()
  app.graph = layout(rows, rows[0]?.sha === 'wip' ? 'wip' : (app.snap?.status.head.sha ?? null))
}

export async function loadMore() {
  if (!app.more || refreshing) return
  limit += PAGE * 2
  await refresh()
}
export async function setSolo(refs: string[]) {
  app.solo = refs
  await refresh()
}
export async function toggleHidden(ref: string) {
  const path = app.place!.path
  const h = app.cfg.settings.hidden[path] ?? []
  app.cfg.settings.hidden[path] = h.includes(ref) ? h.filter((x) => x !== ref) : [...h, ref]
  save()
  await refresh()
}

export async function select(sha: string | null, add = false) {
  if (add && sha && sha !== 'wip' && app.selected && app.selected !== 'wip') {
    if (sha !== app.selected) app.extra = app.extra.includes(sha) ? app.extra.filter((x) => x !== sha) : [...app.extra, sha]
    return
  }
  app.extra = []
  app.selected = sha
  if (!sha || sha === 'wip') {
    app.detail = null
    return
  }
  const mine = visit
  try {
    const d = await api<CommitDetail>('commit', { path: app.place!.path, sha })
    if (mine === visit && app.selected === sha) app.detail = d
  } catch (e) {
    if (mine === visit) fail(e)
  }
}

/** Brings a commit into view, loading more history when needed. */
export async function reveal(sha: string) {
  app.tab = 'graph'
  app.center = null
  app.results = null
  if (app.solo.length) await setSolo([])
  while (!app.commits.some((c) => c.sha === sha) && app.more) await loadMore()
  await select(sha)
  scrollTo.sha = sha
  scrollTo.n++
}
export const scrollTo = $state({ sha: '', n: 0 })

export async function search(q: string) {
  app.query = q
  if (!q.trim()) {
    app.results = null
    return
  }
  try {
    const r = await api<Commit[]>('search', { path: app.place!.path, query: q })
    if (app.query === q) {
      app.results = r
      app.center = null
      app.tab = 'graph'
    }
  } catch (e) {
    fail(e)
  }
}

// ---------- Running git ----------

export function fail(e: unknown) {
  const x = e as GitError
  if (x.kind === 'cancelled') return toast('info', t('İptal edildi', 'Cancelled'))
  const [title, ...rest] = (x.message || String(e)).split('\n').filter((l) => l.trim() && !l.startsWith('hint:'))
  toast('error', (title ?? t('Bilinmeyen hata', 'Unknown error')).replace(/^(fatal|error): /, ''), rest.join('\n') || undefined)
}

const NETWORK = new Set(['fetch', 'pull', 'push', 'remote-add', 'submodule-update', 'submodule-add', 'lfs-pull', 'remote-branch-delete', 'tag-push', 'tag-delete-remote'])

export async function withBusy<T>(label: string, network: boolean, f: (op: string | null) => Promise<T>): Promise<T> {
  const op = network ? crypto.randomUUID() : null
  const me = { label, op, text: '' }
  app.busy = me
  const timer = op
    ? setInterval(async () => {
        const text = await api<string | null>('progress', { id: op }).catch(() => null)
        if (text && app.busy?.op === op) app.busy.text = text
      }, 300)
    : undefined
  try {
    return await f(op)
  } finally {
    clearInterval(timer)
    if (app.busy?.label === label) app.busy = null
  }
}

type RunOptions = { label: string; done?: string; path?: string; undo?: { undo: Action; redo: Action } | false; raw?: boolean }

/**
 * Runs one action in the open repository, reloads it, and turns the failures git
 * reports most often into a next step. Returns null when it did not go through.
 */
export async function run(action: Action, o: RunOptions): Promise<Outcome | null> {
  const path = o.path ?? app.place!.path
  try {
    const r = await withBusy(o.label, NETWORK.has(action.do), (op) => api<Outcome>('run', { path, action, op }))
    if (o.undo !== false) remember(path, action, r, o)
    await after(path)
    if (o.done) toast('ok', o.done)
    return r
  } catch (e) {
    await after(path)
    if (o.raw) throw e
    return recover(e as GitError, action, o)
  }
}
async function after(path: string) {
  if (app.place?.path === path) await refresh()
  else await refreshSums([path])
}

async function recover(e: GitError, action: Action, o: RunOptions): Promise<Outcome | null> {
  switch (e.kind) {
    case 'conflict':
      app.tab = 'graph'
      app.center = null
      await select('wip')
      toast('info', t('Çakışma var', 'There are conflicts'), t('Sağ panelden çakışan dosyaları çöz, sonra devam et.', 'Resolve the conflicted files on the right, then continue.'))
      return null
    case 'dirty':
      if (action.do === 'checkout' && !action.stash) {
        const v = await ask({
          title: t('Commit edilmemiş değişikliklerin var', 'You have uncommitted changes'),
          body: t('Bu değişiklikler geçişte ezilirdi. Gitty onları stash’e alıp geçişten sonra geri uygulayabilir.', 'Switching would overwrite them. Gitty can stash them and bring them back after switching.'),
          confirm: t('Yanımda taşı', 'Bring them along'),
        })
        return v ? run({ ...action, stash: true }, o) : null
      }
      break
    case 'rejected': {
      const v = await ask({
        title: t('Uzak dalda sende olmayan commit’ler var', 'The remote has commits you don’t have'),
        body: t('Önce pull yapabilirsin. Zorla push, uzak daldaki o commit’lerin üzerine yazar.', 'Pull first to combine them. Force push replaces those commits on the remote.'),
        confirm: t('Pull yap, sonra push et', 'Pull, then push'),
        alt: { label: t('Zorla push et', 'Force push'), value: 'force' },
      })
      if (!v) return null
      if (v.alt === 'force') return run({ ...action, force: true }, o)
      return (await pull()) ? run(action, o) : null
    }
    case 'diverged': {
      const v = await ask({
        title: t('Yerel ve uzak dal ayrışmış', 'Local and remote have diverged'),
        body: t('İki tarafta da farklı commit’ler var. Nasıl birleştirilsin?', 'Each side has commits the other lacks. How should they be combined?'),
        confirm: 'Merge',
        alt: { label: 'Rebase', value: 'rebase' },
      })
      return v ? run({ ...action, do: 'pull', mode: v.alt ?? 'merge' }, o) : null
    }
    case 'unmerged': {
      const v = await ask({
        title: t(`“${action.name}” birleştirilmemiş`, `“${action.name}” is not merged`),
        body: t('Bu daldaki bazı commit’ler başka bir dalda yok. Silersen yalnızca reflog’dan ulaşabilirsin.', 'Some of its commits exist on no other branch. After deleting, only the reflog can reach them.'),
        confirm: t('Yine de sil', 'Delete anyway'),
        danger: true,
      })
      return v ? run({ ...action, force: true }, o) : null
    }
    case 'identity': {
      const v = await ask({
        title: t('Commit’ler için kimlik gerekli', 'Commits need an identity'),
        body: t('Git kim olduğunu bilmiyor. Bu bilgi bu workspace’teki depolarda kullanılacak.', 'Git does not know who you are. This will be used for repositories in this workspace.'),
        fields: [{ key: 'name', label: t('Ad', 'Name') }, { key: 'email', label: t('E-posta', 'Email') }],
        confirm: t('Kaydet', 'Save'),
      })
      if (!v) return null
      app.ws!.identity = { name: v.name, email: v.email }
      await saveNow()
      return run(action, o)
    }
    case 'auth':
      toast('error', t('Uzak depoya giriş yapılamadı', 'Could not sign in to the remote'), t('Bu workspace’in GitHub hesabını veya git kimlik bilgilerini kontrol et.\n', 'Check this workspace’s GitHub account or your git credentials.\n') + e.message)
      return null
  }
  fail(e)
  return null
}

// ---------- Undo ----------

const RESETS = new Set(['merge', 'rebase', 'rebase-interactive', 'pull', 'reset', 'cherry-pick', 'revert', 'fast-forward', 'patch-apply'])
function remember(path: string, a: Action, r: Outcome, o: RunOptions) {
  const moved = r.before.sha !== r.after.sha || r.before.branch !== r.after.branch
  let pair = o.undo || null
  if (!pair && moved && r.before.sha && r.after.sha) {
    if (a.do === 'commit') pair = { undo: { do: 'reset', target: r.before.sha, mode: 'soft' }, redo: { do: 'reset', target: r.after.sha, mode: 'soft' } }
    else if (a.do === 'checkout' || a.do === 'branch-create') {
      const to = (h: Head) => (h.branch ? { do: 'checkout', target: h.branch, kind: 'branch' } : { do: 'checkout', target: h.sha, kind: 'commit' })
      pair = { undo: to(r.before), redo: to(r.after) }
    } else if (RESETS.has(a.do) && r.before.branch === r.after.branch)
      pair = { undo: { do: 'reset', target: r.before.sha, mode: 'keep' }, redo: { do: 'reset', target: r.after.sha, mode: 'keep' } }
  }
  if (!pair) return
  const u = (app.undo[path] ??= { back: [], forward: [] })
  u.back.push({ label: o.label, ...pair, before: r.before, after: r.after })
  if (u.back.length > 30) u.back.shift()
  u.forward = []
}
export async function undo(dir: 'back' | 'forward') {
  const path = app.place!.path
  const u = app.undo[path]
  const e = u?.[dir].at(-1)
  if (!e || !app.snap) return
  const want = dir === 'back' ? e.after : e.before
  const now = app.snap.status.head
  if (now.sha !== want.sha || now.branch !== want.branch) {
    app.undo[path] = { back: [], forward: [] }
    return toast('info', t('Geri alınamıyor', 'Cannot undo'), t('Depo o işlemden sonra başka bir yerden değişmiş.', 'The repository changed elsewhere since that action.'))
  }
  const r = await run(dir === 'back' ? e.undo : e.redo, { label: dir === 'back' ? t('Geri alınıyor', 'Undoing') : t('Yineleniyor', 'Redoing'), undo: false })
  if (!r) return
  u[dir].pop()
  u[dir === 'back' ? 'forward' : 'back'].push(e)
  toast('ok', (dir === 'back' ? t('Geri alındı: ', 'Undid: ') : t('Yinelendi: ', 'Redid: ')) + e.label)
}

// ---------- Sync ----------

export const fetchAll = () => run({ do: 'fetch', prune: true }, { label: t('Fetch ediliyor', 'Fetching'), done: t('Uzak depolar güncel', 'Remotes are up to date') })

export async function pull(mode = app.cfg.settings.pull): Promise<Outcome | null> {
  const b = app.branch
  if (!b) {
    toast('info', t('Pull için bir dalda olmalısın', 'Switch to a branch to pull'))
    return null
  }
  if (!b.upstream || b.gone) {
    toast('info', t('Bu dal henüz uzak bir dalı izlemiyor', 'This branch does not track a remote branch yet'))
    return null
  }
  return run({ do: 'pull', mode }, { label: t('Pull yapılıyor', 'Pulling'), done: t('Pull tamamlandı', 'Pulled') })
}

export async function pickRemote(title: string): Promise<string | null> {
  const r = app.snap?.remotes ?? []
  if (r.length === 1) return r[0].name
  if (!r.length) return null
  const v = await ask({ title, confirm: t('Seç', 'Choose'), fields: [{ key: 'remote', label: t('Uzak depo', 'Remote'), type: 'select', value: r.some((x) => x.name === 'origin') ? 'origin' : r[0].name, options: r.map((x) => ({ value: x.name, label: x.name })) }] })
  return v?.remote ?? null
}

export async function push(o: { force?: boolean; tags?: boolean; branch?: string } = {}) {
  const b = o.branch ? app.snap!.branches.find((x) => x.name === o.branch) : app.branch
  if (!b) return toast('info', t('Push için bir dalda olmalısın', 'Switch to a branch to push'))
  if (!app.snap!.remotes.length) return publish()
  const label = t('Push ediliyor', 'Pushing')
  const done = t(`${b.name} push edildi`, `Pushed ${b.name}`)
  const tracked = b.upstream && !b.gone ? app.snap!.remotes.filter((r) => b.upstream!.startsWith(r.name + '/')).sort((x, y) => y.name.length - x.name.length)[0] : null
  if (tracked)
    return run({ do: 'push', remote: tracked.name, branch: b.name, to: b.upstream!.slice(tracked.name.length + 1), force: !!o.force, tags: !!o.tags }, { label, done })
  const remote = await pickRemote(t('Dal nereye yayınlansın?', 'Publish the branch where?'))
  if (remote) return run({ do: 'push', remote, branch: b.name, upstream: true, force: !!o.force, tags: !!o.tags }, { label, done })
}

export async function publish() {
  const v = await ask({
    title: t('GitHub’da yayınla', 'Publish to GitHub'),
    body: t('Bu deponun uzak deposu yok. GitHub’da yeni bir depo açılıp commit’lerin gönderilecek.', 'This repository has no remote. A new GitHub repository will be created and your commits pushed.'),
    fields: [
      { key: 'name', label: t('Depo adı', 'Repository name'), value: app.snap!.name.replace(/[^\w.-]+/g, '-') },
      { key: 'description', label: t('Açıklama', 'Description'), optional: true },
      { key: 'visibility', label: t('Görünürlük', 'Visibility'), type: 'select', value: 'private', options: [{ value: 'private', label: t('Gizli', 'Private') }, { value: 'public', label: t('Herkese açık', 'Public') }] },
    ],
    confirm: t('Yayınla', 'Publish'),
  })
  if (!v) return
  try {
    const path = app.place!.path
    await withBusy(t('Yayınlanıyor', 'Publishing'), true, (op) => api('gh_publish', { path, op, name: v.name, description: v.description ?? '', private: v.visibility === 'private' }))
    toast('ok', t('GitHub’da yayınlandı', 'Published to GitHub'))
  } catch (e) {
    fail(e)
  }
  await refresh()
}

// ---------- Staying current ----------

async function backgroundFetch() {
  const p = app.place
  if (p?.kind !== 'repo' || app.busy || !app.snap?.remotes.length) return
  await api('run', { path: p.path, action: { do: 'fetch', prune: true, background: true } }).catch(() => {})
  if (app.place?.path === p.path) await poll()
}

let polling = false
export async function poll() {
  const p = app.place
  if (polling || app.busy || document.hidden || !app.ready) return
  polling = true
  try {
    if (p?.kind === 'repo' && app.snap) {
      const s = await api<string>('signature', { path: p.path })
      if (app.place?.path === p.path && s !== app.snap?.signature) await refresh()
    } else if (p?.kind === 'folder') await refreshSums(workspaceRepos().filter((r) => r.startsWith(p.path)))
  } catch {
    if (app.place?.path === p?.path && p?.kind === 'repo') await refresh()
  } finally {
    polling = false
  }
}
export function keepCurrent() {
  const a = setInterval(() => document.hasFocus() && poll(), 4000)
  let last = Date.now()
  const b = setInterval(() => {
    const m = app.cfg.settings.fetchMin
    if (m > 0 && Date.now() - last > m * 60000) {
      last = Date.now()
      void backgroundFetch()
    }
  }, 30000)
  const focus = () => void poll()
  window.addEventListener('focus', focus)
  return () => {
    clearInterval(a)
    clearInterval(b)
    window.removeEventListener('focus', focus)
  }
}

export const showUndoKey = (shift: boolean) => void undo(shift ? 'forward' : 'back')
/** Repositories at or below a path, as far as they have been found. */
export const bulkPaths = (path: string) => workspaceRepos().filter((r) => r === path || r.startsWith(path + '/') || r.startsWith(path + '\\'))
