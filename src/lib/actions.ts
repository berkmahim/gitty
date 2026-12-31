import { api, pickFile, pickFolder, pickSave } from './api'
import {
  addPath, app, ask, fail, go, openMenu, pull, push, pickRemote, rebasing, refresh, refreshSums, reveal, run, scanEntry, select, setSolo, t, toast, toggleHidden, withBusy,
  type MenuItem,
} from './store.svelte'
import type { Commit, FileStatus, RemoteBranch, Stash, Tag, Branch, Worktree, Submodule, Remote } from './types'
import { base, copy, dirOf, join, short } from './util'

const repo = () => app.place!.path
const cur = () => app.snap?.status.head.branch ?? null
const copied = (text: string) => copy(text).then(() => toast('ok', t('Kopyalandı', 'Copied'), text), fail)

/** Browser address of the repository on its host, when it has one. */
export function webUrl(): string | null {
  const r = app.snap?.remotes.find((x) => x.name === 'origin') ?? app.snap?.remotes[0]
  const m = r?.url.replace(/\.git\/?$/, '').match(/^(?:https?:\/\/(?:[^@/]+@)?|ssh:\/\/(?:[^@/]+@)?|(?:[^@/\s]+@))([^:/]+)(?::\d+(?=\/))?[:/](.+)$/)
  return m ? `https://${m[1]}/${m[2]}` : null
}
export const openUrl = (url: string) => api('open_url', { url }).catch(fail)

// ---------- Opening ----------

export async function openFolder() {
  const p = await pickFolder(t('Depo veya klasör seç', 'Choose a repository or folder'))
  if (p) await addPath(p)
}
export async function initRepo() {
  const p = await pickFolder(t('Yeni depo için klasör seç', 'Choose a folder for the new repository'))
  if (!p) return
  try {
    await api('init', { path: p })
    await addPath(p)
  } catch (e) {
    fail(e)
  }
}
export async function cloneRepo(url = '') {
  const v = await ask({
    title: t('Depo klonla', 'Clone a repository'),
    fields: [
      { key: 'url', label: t('Depo adresi', 'Repository URL'), value: url, placeholder: 'https://github.com/owner/repo.git' },
      { key: 'parent', label: t('Hangi klasöre', 'Into folder'), type: 'folder', value: app.ws?.entries.find((e) => e.kind === 'folder')?.path ?? '' },
      { key: 'name', label: t('Klasör adı', 'Folder name'), optional: true, hint: t('Boş bırakırsan depo adı kullanılır.', 'Leave empty to use the repository name.') },
    ],
    confirm: t('Klonla', 'Clone'),
  })
  if (!v) return
  const name = v.name?.trim() || v.url.trim().replace(/\/+$/, '').replace(/\.git$/, '').split(/[/:\\]/).pop()
  try {
    const p = await withBusy(t('Klonlanıyor', 'Cloning'), true, (op) => api<string>('clone', { url: v.url, parent: v.parent, name, op }))
    const holder = app.ws!.entries.find((e) => e.kind === 'folder' && p.startsWith(e.path))
    if (holder) {
      await scanEntry(holder)
      await go({ kind: 'repo', path: p })
    } else await addPath(p)
    toast('ok', t('Klonlandı', 'Cloned'), p)
  } catch (e) {
    fail(e)
  }
}

export const openExternally = (path: string): MenuItem[] => [
  { label: t('Editörde aç', 'Open in editor'), run: () => void api('editor', { path, command: app.cfg.settings.editor }).catch(fail) },
  { label: t('Terminalde aç', 'Open in terminal'), run: () => void api('terminal', { path }).catch(fail) },
  { label: t('Dosya yöneticisinde göster', 'Show in file manager'), run: () => void api('reveal', { path }).catch(fail) },
  { label: t('Yolu kopyala', 'Copy path'), run: () => void copied(path) },
]

/** Runs the same sync action over many repositories and reports what failed. */
export async function bulk(kind: 'fetch' | 'pull' | 'push', paths: string[]) {
  const label = { fetch: t('Hepsi fetch ediliyor', 'Fetching all'), pull: t('Hepsi pull ediliyor', 'Pulling all'), push: t('Hepsi push ediliyor', 'Pushing all') }[kind]
  const todo = paths.filter((p) => {
    const s = app.sums[p]
    if (!s || s.error) return false
    return kind === 'fetch' ? !!s.remote || !!s.upstream : kind === 'pull' ? !!s.upstream && s.behind > 0 : !!s.upstream && s.ahead > 0
  })
  if (!todo.length) return toast('info', t('Yapılacak bir şey yok', 'Nothing to do'), kind === 'pull' ? t('Önce fetch yaparak uzaktaki yenilikleri kontrol edebilirsin.', 'Fetch first to check for new commits.') : undefined)
  const bad: string[] = []
  await withBusy(label, false, async () => {
    const queue = [...todo]
    await Promise.all(
      Array.from({ length: Math.min(5, queue.length) }, async () => {
        for (let p = queue.shift(); p; p = queue.shift()) {
          const action = kind === 'fetch' ? { do: 'fetch', prune: true } : kind === 'pull' ? { do: 'pull', mode: app.cfg.settings.pull } : { do: 'push' }
          await api('run', { path: p, action }).catch((e) => bad.push(`${base(p!)}: ${String(e.message).split('\n')[0]}`))
        }
      }),
    )
  })
  await refreshSums(paths)
  if (app.place?.kind === 'repo') await refresh()
  if (bad.length) toast('error', t(`${bad.length} depoda sorun çıktı`, `${bad.length} repositories failed`), bad.join('\n'))
  else toast('ok', t(`${todo.length} depo tamamlandı`, `${todo.length} repositories done`))
}

// ---------- Branches ----------

export const checkout = (target: string, kind: 'branch' | 'remote' | 'commit') =>
  run({ do: 'checkout', target, kind }, { label: t('Dal değiştiriliyor', 'Switching'), done: t(`${kind === 'commit' ? short(target) : target} üzerindesin`, `Now on ${kind === 'commit' ? short(target) : target}`) })

export async function newBranch(start?: string, startLabel?: string) {
  const v = await ask({
    title: t('Yeni dal', 'New branch'),
    body: t(`Başlangıç noktası: ${startLabel ?? (cur() || 'HEAD')}`, `Starts at ${startLabel ?? (cur() || 'HEAD')}`),
    fields: [
      { key: 'name', label: t('Dal adı', 'Branch name'), placeholder: 'feature/…' },
      { key: 'checkout', label: t('Oluşturunca bu dala geç', 'Switch to it after creating'), type: 'check', value: true },
    ],
    confirm: t('Dal oluştur', 'Create branch'),
  })
  if (!v) return
  const name = v.name.trim().replace(/\s+/g, '-')
  await run(
    { do: 'branch-create', name, start: start ?? null, checkout: v.checkout },
    {
      label: t('Dal oluşturuluyor', 'Creating branch'),
      done: t(`${name} oluşturuldu`, `Created ${name}`),
      undo: v.checkout ? undefined : { undo: { do: 'branch-delete', name, force: true }, redo: { do: 'branch-create', name, start: start ?? null, checkout: false } },
    },
  )
}

export async function merge(target: string) {
  const v = await ask({
    title: t(`${target}, ${cur()} dalına birleştirilsin mi?`, `Merge ${target} into ${cur()}?`),
    fields: [{
      key: 'mode', label: t('Yöntem', 'Method'), type: 'select', value: 'default',
      options: [
        { value: 'default', label: t('Mümkünse ileri sar', 'Fast-forward if possible') },
        { value: 'no-ff', label: t('Her zaman merge commit’i oluştur', 'Always create a merge commit') },
        { value: 'squash', label: t('Tek değişiklikte topla (squash)', 'Squash into one change') },
        { value: 'ff-only', label: t('Yalnızca ileri sar', 'Fast-forward only') },
      ],
    }],
    confirm: 'Merge',
  })
  if (v) await run({ do: 'merge', target, mode: v.mode }, { label: t('Birleştiriliyor', 'Merging'), done: v.mode === 'squash' ? t('Değişiklikler hazır, commit atabilirsin', 'Changes are staged and ready to commit') : t(`${target} birleştirildi`, `Merged ${target}`) })
}
export async function rebase(onto: string, label = onto) {
  const v = await ask({
    title: t(`${cur()} dalı ${label} üzerine taşınsın mı?`, `Rebase ${cur()} onto ${label}?`),
    body: t('Commit’lerin yeniden yazılır. Dal daha önce push edildiyse zorla push gerekir.', 'Its commits are rewritten. If the branch was already pushed, it will need a force push.'),
    confirm: 'Rebase',
  })
  if (v) await run({ do: 'rebase', onto, autostash: true }, { label: t('Rebase yapılıyor', 'Rebasing'), done: t('Rebase tamamlandı', 'Rebased') })
}

export async function deleteBranch(b: Branch) {
  const remote = b.upstream && !b.gone
  const v = await ask({
    title: t(`${b.name} silinsin mi?`, `Delete ${b.name}?`),
    fields: remote ? [{ key: 'remote', label: t(`${b.upstream} dalını da sil`, `Also delete ${b.upstream}`), type: 'check', value: false }] : [],
    confirm: t('Dalı sil', 'Delete branch'),
    danger: true,
  })
  if (!v) return
  const r = await run({ do: 'branch-delete', name: b.name, force: false }, {
    label: t(`${b.name} siliniyor`, `Deleting ${b.name}`), done: t(`${b.name} silindi`, `Deleted ${b.name}`),
    undo: { undo: { do: 'branch-create', name: b.name, start: b.sha, checkout: false }, redo: { do: 'branch-delete', name: b.name, force: true } },
  })
  if (r && v.remote) {
    const rb = app.snap!.remoteBranches.find((x) => `${x.remote}/${x.name}` === b.upstream)
    if (rb) await run({ do: 'remote-branch-delete', remote: rb.remote, name: rb.name }, { label: t('Uzak dal siliniyor', 'Deleting remote branch'), done: t('Uzak dal silindi', 'Remote branch deleted') })
  }
}

const visibility = (ref: string, short: string): MenuItem[] => [
  app.solo.includes(ref)
    ? { label: t('Tüm dalları göster', 'Show all branches'), run: () => void setSolo([]) }
    : { label: t('Yalnızca bunu göster', 'Show only this'), run: () => void setSolo([ref]) },
  { label: (app.cfg.settings.hidden[repo()] ?? []).includes(ref) ? t('Grafikte göster', 'Show in graph') : t('Grafikte gizle', 'Hide from graph'), run: () => void toggleHidden(ref), disabled: short === cur() },
]

export function branchMenu(e: MouseEvent, b: Branch) {
  const other = !b.current && !!cur()
  const items: MenuItem[] = [
    { label: t('Bu dala geç', 'Switch to branch'), run: () => void checkout(b.name, 'branch'), disabled: b.current },
    '-',
    ...(b.current ? [{ label: 'Pull', run: () => void pull(), disabled: !b.upstream || b.gone }] : [{ label: t('Uzak dala ileri sar', 'Fast-forward to remote'), run: () => void run({ do: 'fast-forward', branch: b.name, upstream: b.upstream }, { label: t('İleri sarılıyor', 'Fast-forwarding'), undo: false, done: t(`${b.name} güncellendi`, `Updated ${b.name}`) }), disabled: !b.upstream || b.gone || !b.behind }]),
    { label: b.upstream && !b.gone ? 'Push' : t('Yayınla (push)', 'Publish (push)'), run: () => void push({ branch: b.name }) },
    { label: t('Zorla push', 'Force push'), danger: true, disabled: !b.upstream || b.gone, run: () => void forcePush(b.name) },
    { label: t('İzlenen uzak dalı ayarla…', 'Set upstream…'), run: () => void setUpstream(b), disabled: !app.snap!.remoteBranches.length },
    '-',
    { label: t(`${cur()} içine birleştir…`, `Merge into ${cur()}…`), run: () => void merge(b.name), disabled: !other },
    { label: t(`${cur()} dalını bunun üzerine rebase et…`, `Rebase ${cur()} onto this…`), run: () => void rebase(b.name), disabled: !other },
    { label: t(`${cur()} ile karşılaştır`, `Compare with ${cur()}`), run: () => void compareWith(b.name), disabled: !other },
    { label: t('Pull request aç…', 'Open pull request…'), run: () => void createPull(b.name), disabled: !webUrl() },
    '-',
    { label: t('Buradan yeni dal…', 'New branch from here…'), run: () => void newBranch(b.name, b.name) },
    { label: t('Buraya tag ekle…', 'Tag here…'), run: () => void newTag(b.sha, b.name) },
    { label: t('Worktree olarak aç…', 'Open in a worktree…'), run: () => void addWorktree(b.name), disabled: b.current || !!b.worktree },
    '-',
    ...visibility(`refs/heads/${b.name}`, b.name),
    { label: t('Adı kopyala', 'Copy name'), run: () => void copied(b.name) },
    { label: t('Yeniden adlandır…', 'Rename…'), run: () => void renameBranch(b) },
    { label: t('Sil…', 'Delete…'), danger: true, disabled: b.current, run: () => void deleteBranch(b) },
  ]
  openMenu(e, items)
}
export async function forcePush(branch?: string) {
  const v = await ask({
    title: t(`${branch ?? cur()} zorla push edilsin mi?`, `Force push ${branch ?? cur()}?`),
    body: t('Uzak dal senin yerel halinle değiştirilir. Son fetch’ten sonra başkası push ettiyse Git bunu reddeder.', 'The remote branch is replaced with your local one. Git refuses if someone pushed since your last fetch.'),
    confirm: t('Zorla push et', 'Force push'),
    danger: true,
  })
  if (v) await push({ force: true, branch })
}
async function setUpstream(b: Branch) {
  const all = app.snap!.remoteBranches.map((r) => `${r.remote}/${r.name}`)
  const v = await ask({
    title: t(`${b.name} hangi uzak dalı izlesin?`, `Which remote branch should ${b.name} track?`),
    fields: [{ key: 'u', label: t('Uzak dal', 'Remote branch'), type: 'select', value: b.upstream ?? all.find((x) => x.endsWith('/' + b.name)) ?? all[0], options: [{ value: '', label: t('Hiçbiri', 'None') }, ...all.map((x) => ({ value: x, label: x }))], optional: true }],
    confirm: t('Kaydet', 'Save'),
  })
  if (v) await run({ do: 'set-upstream', branch: b.name, upstream: v.u || null }, { label: t('Kaydediliyor', 'Saving') })
}
async function renameBranch(b: Branch) {
  const v = await ask({ title: t(`${b.name} yeniden adlandırılsın`, `Rename ${b.name}`), fields: [{ key: 'to', label: t('Yeni ad', 'New name'), value: b.name }], confirm: t('Yeniden adlandır', 'Rename') })
  if (v && v.to !== b.name) await run({ do: 'branch-rename', from: b.name, to: v.to }, { label: t('Yeniden adlandırılıyor', 'Renaming'), undo: false })
}

export function remoteBranchMenu(e: MouseEvent, b: RemoteBranch) {
  const name = `${b.remote}/${b.name}`
  openMenu(e, [
    { label: t('Bu dala geç', 'Switch to branch'), run: () => void checkout(name, 'remote') },
    '-',
    { label: t(`${cur()} içine birleştir…`, `Merge into ${cur()}…`), run: () => void merge(name), disabled: !cur() },
    { label: t(`${cur()} dalını bunun üzerine rebase et…`, `Rebase ${cur()} onto this…`), run: () => void rebase(name), disabled: !cur() },
    { label: t(`${cur()} ile karşılaştır`, `Compare with ${cur()}`), run: () => void compareWith(name), disabled: !cur() },
    { label: t('Buradan yeni dal…', 'New branch from here…'), run: () => void newBranch(name, name) },
    '-',
    ...visibility(`refs/remotes/${name}`, name),
    { label: t('Adı kopyala', 'Copy name'), run: () => void copied(name) },
    { label: t('Uzak depodan sil…', 'Delete from remote…'), danger: true, run: () => void deleteRemoteBranch(b) },
  ])
}
async function deleteRemoteBranch(b: RemoteBranch) {
  const v = await ask({ title: t(`${b.remote} üzerindeki ${b.name} silinsin mi?`, `Delete ${b.name} on ${b.remote}?`), body: t('Dal herkes için silinir.', 'It is removed for everyone.'), confirm: t('Uzak dalı sil', 'Delete remote branch'), danger: true })
  if (v) await run({ do: 'remote-branch-delete', remote: b.remote, name: b.name }, { label: t('Uzak dal siliniyor', 'Deleting remote branch'), done: t('Uzak dal silindi', 'Remote branch deleted') })
}

/** Dropping one branch on another offers the ways to combine them. */
export function dropMenu(e: MouseEvent, from: string, to: string) {
  if (from === to) return
  const local = app.snap!.branches.some((b) => b.name === to)
  const onto = async (f: () => Promise<unknown>) => {
    if (cur() !== to && !(await checkout(to, local ? 'branch' : 'remote'))) return
    await f()
  }
  openMenu(e, [
    { label: t(`${from} → ${to} içine birleştir…`, `Merge ${from} into ${to}…`), run: () => void onto(() => merge(from)) },
    { label: t(`${from} dalını ${to} üzerine rebase et…`, `Rebase ${from} onto ${to}…`), disabled: !app.snap!.branches.some((b) => b.name === from), run: async () => { if (cur() === from || (await checkout(from, 'branch'))) await rebase(to) } },
    { label: t(`${from} → ${to} pull request aç…`, `Open pull request ${from} → ${to}…`), disabled: !webUrl(), run: () => void createPull(from, to) },
  ])
}

// ---------- Commits ----------

export async function compareWith(ref: string, head = 'HEAD') {
  try {
    const c = await api<{ ahead: Commit[]; behind: Commit[]; files: { path: string; oldPath: string | null }[]; base: string | null }>('compare', { path: repo(), a: ref, b: head })
    if (!c.files.length) return toast('info', t('İçerik aynı', 'No differences'), t(`${c.ahead.length} commit ileride, ${c.behind.length} commit geride`, `${c.ahead.length} commits ahead, ${c.behind.length} behind`))
    const source = { kind: 'range' as const, a: c.base ?? ref, b: head }
    const list = c.files.map((f) => ({ path: f.path, old: f.oldPath, source }))
    app.tab = 'graph'
    app.center = { kind: 'diff', source, file: list[0].path, old: list[0].old, list }
    toast('info', t(`${c.files.length} dosya farklı`, `${c.files.length} files differ`), t(`${c.ahead.length} commit ileride, ${c.behind.length} commit geride. Dosyalar arasında yukarıdaki oklarla gez.`, `${c.ahead.length} commits ahead, ${c.behind.length} behind. Use the arrows above to move between files.`))
  } catch (e) {
    fail(e)
  }
}

async function reset(sha: string, mode: 'soft' | 'mixed' | 'hard') {
  if (mode === 'hard') {
    const v = await ask({
      title: t(`${cur() ?? 'HEAD'} ${short(sha)} commit’ine sıfırlansın mı?`, `Reset ${cur() ?? 'HEAD'} to ${short(sha)}?`),
      body: t('Commit edilmemiş tüm değişikliklerin kalıcı olarak silinir. Commit’lere geri al ile dönebilirsin.', 'All uncommitted changes are permanently lost. Undo can bring the commits back.'),
      confirm: t('Sıfırla ve değişiklikleri sil', 'Reset and discard changes'),
      danger: true,
    })
    if (!v) return
  }
  await run({ do: 'reset', target: sha, mode }, { label: t('Sıfırlanıyor', 'Resetting'), done: t(`${short(sha)} noktasındasın`, `Reset to ${short(sha)}`) })
}

/** Commits on the current branch from HEAD down to and including `sha`, along first parents. */
function chain(sha: string): Commit[] | null {
  const by = new Map(app.commits.map((c) => [c.sha, c]))
  const out: Commit[] = []
  for (let c = by.get(app.snap?.status.head.sha ?? ''); c; c = by.get(c.parents[0])) {
    out.push(c)
    if (c.sha === sha) return out
  }
  return null
}
export function interactiveRebase(sha: string) {
  const list = chain(sha)
  if (!list) return toast('info', t('Bu commit bulunduğun dalda değil', 'That commit is not on the current branch'))
  if (list.some((c) => c.parents.length > 1)) return toast('info', t('Bu aralıkta merge commit’i var', 'This range contains a merge commit'), t('Etkileşimli rebase merge’leri düzleştirir; daha yeni bir commit seç.', 'Interactive rebase would flatten it. Pick a later commit.'))
  rebasing.now = { base: list[list.length - 1].parents[0] ?? null, commits: list }
}

export function commitMenu(e: MouseEvent, c: Commit) {
  if (c.stash !== undefined) {
    const s = app.snap!.stashes.find((x) => x.sha === c.sha)
    return s && stashMenu(e, s)
  }
  const head = app.snap?.status.head.sha
  const picked = app.extra.length && app.selected ? [app.selected, ...app.extra] : null
  const order = (shas: string[]) => app.commits.filter((x) => shas.includes(x.sha)).map((x) => x.sha).reverse()
  const url = webUrl()
  if (picked && picked.includes(c.sha)) {
    return openMenu(e, [
      { label: t(`${picked.length} commit’i cherry-pick et`, `Cherry-pick ${picked.length} commits`), run: () => void run({ do: 'cherry-pick', shas: order(picked) }, { label: 'Cherry-pick', done: t('Commit’ler uygulandı', 'Commits applied') }) },
      { label: t('Seçili iki commit’i karşılaştır', 'Compare the two commits'), disabled: picked.length !== 2, run: () => { const [a, b] = order(picked); void compareWith(a, b) } },
    ])
  }
  openMenu(e, [
    { label: t('Buradan yeni dal…', 'New branch here…'), run: () => void newBranch(c.sha, short(c.sha)) },
    { label: t('Buraya tag ekle…', 'Tag here…'), run: () => void newTag(c.sha, short(c.sha)) },
    { label: t('Bu commit’e geç (detached)', 'Check out this commit (detached)'), run: () => void checkout(c.sha, 'commit'), disabled: c.sha === head && !cur() },
    '-',
    { label: t(`${cur() ?? 'HEAD'} üzerine cherry-pick`, `Cherry-pick onto ${cur() ?? 'HEAD'}`), run: () => void run({ do: 'cherry-pick', shas: [c.sha] }, { label: 'Cherry-pick', done: t('Commit uygulandı', 'Commit applied') }), disabled: c.parents.length > 1 },
    { label: t('Geri çeviren commit oluştur (revert)', 'Revert commit'), run: () => void run({ do: 'revert', sha: c.sha, merge: c.parents.length > 1 }, { label: 'Revert', done: t('Revert commit’i oluşturuldu', 'Revert commit created') }) },
    { label: t(`${cur() ?? 'HEAD'} dalını buraya rebase et…`, `Rebase ${cur() ?? 'HEAD'} onto here…`), run: () => void rebase(c.sha, short(c.sha)), disabled: !cur() },
    { label: t('Buradan itibaren etkileşimli rebase…', 'Interactive rebase from here…'), run: () => interactiveRebase(c.sha), disabled: !cur() },
    { label: t(`${cur() ?? 'HEAD'} dalını buraya sıfırla`, `Reset ${cur() ?? 'HEAD'} to here`), sub: [
      { label: t('Soft: değişiklikler hazır kalsın', 'Soft: keep changes staged'), run: () => void reset(c.sha, 'soft') },
      { label: t('Mixed: değişiklikler dosyada kalsın', 'Mixed: keep changes in files'), run: () => void reset(c.sha, 'mixed') },
      { label: t('Hard: değişiklikleri sil', 'Hard: discard changes'), danger: true, run: () => void reset(c.sha, 'hard') },
    ] },
    '-',
    { label: t('Şimdiki halle karşılaştır', 'Compare with current'), run: () => void compareWith(c.sha), disabled: c.sha === head },
    { label: t('Hatayı bisect ile ara…', 'Bisect from here…'), run: () => void bisect(c) },
    { label: t('Patch olarak kaydet…', 'Save as patch…'), run: () => void savePatch(c), disabled: c.parents.length > 1 },
    '-',
    { label: t('SHA’yı kopyala', 'Copy SHA'), run: () => void copied(c.sha) },
    { label: t('Mesajı kopyala', 'Copy message'), run: () => void copied(c.subject) },
    { label: t('Tarayıcıda aç', 'Open in browser'), run: () => void openUrl(`${url}/commit/${c.sha}`), disabled: !url },
  ])
}
async function bisect(c: Commit) {
  const v = await ask({
    title: t('Hatalı commit’i bul (bisect)', 'Find the bad commit (bisect)'),
    body: t(`${short(c.sha)} sorunsuz, şimdiki HEAD hatalı kabul edilir. Git aradaki commit’leri sırayla açar, sen her birini iyi veya hatalı diye işaretlersin.`, `${short(c.sha)} is taken as good and the current HEAD as bad. Git checks out commits in between, and you mark each one good or bad.`),
    confirm: t('Aramayı başlat', 'Start search'),
  })
  if (v) await run({ do: 'bisect', action: 'start', bad: 'HEAD', good: c.sha }, { label: 'Bisect', undo: false })
}
export async function bisectStep(action: 'good' | 'bad' | 'skip' | 'reset') {
  const r = await run({ do: 'bisect', action }, { label: 'Bisect', undo: false })
  const found = r?.output.match(/^([0-9a-f]{7,64}) is the first bad commit/m)
  if (found) {
    await reveal(found[1])
    toast('ok', t('Hatalı commit bulundu', 'Found the first bad commit'), short(found[1]))
  }
}
async function savePatch(c: Commit) {
  const dest = await pickSave(t('Patch’i kaydet', 'Save patch'), `${c.subject.replace(/[^\p{L}\p{N}]+/gu, '-').slice(0, 50)}.patch`)
  if (dest) await run({ do: 'patch-save', sha: c.sha, dest }, { label: t('Kaydediliyor', 'Saving'), done: t('Patch kaydedildi', 'Patch saved'), undo: false })
}
export async function applyPatch() {
  const file = await pickFile(t('Patch dosyası seç', 'Choose a patch file'))
  if (file) await run({ do: 'patch-apply', file }, { label: t('Patch uygulanıyor', 'Applying patch'), done: t('Patch uygulandı', 'Patch applied') })
}

// ---------- Tags ----------

export async function newTag(sha?: string, label?: string) {
  const v = await ask({
    title: t('Yeni tag', 'New tag'),
    body: t(`${label ?? cur() ?? 'HEAD'} üzerine eklenecek.`, `It will point at ${label ?? cur() ?? 'HEAD'}.`),
    fields: [
      { key: 'name', label: t('Tag adı', 'Tag name'), placeholder: 'v1.0.0' },
      { key: 'message', label: t('Açıklama', 'Message'), type: 'area', optional: true, hint: t('Açıklama yazarsan annotated tag olur.', 'With a message this becomes an annotated tag.') },
      { key: 'push', label: t('Oluşturunca push et', 'Push it after creating'), type: 'check', value: false, when: () => !!app.snap?.remotes.length },
    ],
    confirm: t('Tag oluştur', 'Create tag'),
  })
  if (!v) return
  const r = await run({ do: 'tag-create', name: v.name, target: sha ?? 'HEAD', message: v.message || null }, { label: t('Tag oluşturuluyor', 'Creating tag'), done: t(`${v.name} oluşturuldu`, `Created ${v.name}`), undo: { undo: { do: 'tag-delete', name: v.name }, redo: { do: 'tag-create', name: v.name, target: sha ?? 'HEAD', message: v.message || null } } })
  if (r && v.push) await pushTag(v.name)
}
async function pushTag(name: string) {
  const remote = await pickRemote(t('Tag nereye push edilsin?', 'Push the tag where?'))
  if (remote) await run({ do: 'tag-push', remote, name }, { label: t('Tag push ediliyor', 'Pushing tag'), done: t(`${name} push edildi`, `Pushed ${name}`) })
}
export function tagMenu(e: MouseEvent, g: Tag) {
  openMenu(e, [
    { label: t('Commit’i göster', 'Show commit'), run: () => void reveal(g.sha) },
    { label: t('Bu tag’e geç (detached)', 'Check out tag (detached)'), run: () => void checkout(g.sha, 'commit') },
    { label: t('Buradan yeni dal…', 'New branch from here…'), run: () => void newBranch(g.sha, g.name) },
    '-',
    { label: 'Push', run: () => void pushTag(g.name), disabled: !app.snap!.remotes.length },
    { label: t('Adı kopyala', 'Copy name'), run: () => void copied(g.name) },
    '-',
    { label: t('Sil…', 'Delete…'), danger: true, run: async () => {
      const v = await ask({ title: t(`${g.name} silinsin mi?`, `Delete ${g.name}?`), fields: app.snap!.remotes.length ? [{ key: 'remote', label: t('Uzak depodan da sil', 'Also delete it on the remote'), type: 'check', value: false }] : [], confirm: t('Tag’i sil', 'Delete tag'), danger: true })
      if (!v) return
      const r = await run({ do: 'tag-delete', name: g.name }, { label: t('Tag siliniyor', 'Deleting tag'), done: t(`${g.name} silindi`, `Deleted ${g.name}`), undo: g.annotated ? false : { undo: { do: 'tag-create', name: g.name, target: g.sha, message: null }, redo: { do: 'tag-delete', name: g.name } } })
      const remote = r && v.remote && (await pickRemote(t('Hangi uzak depodan?', 'From which remote?')))
      if (remote) await run({ do: 'tag-delete-remote', remote, name: g.name }, { label: t('Uzak tag siliniyor', 'Deleting remote tag'), done: t('Uzak tag silindi', 'Remote tag deleted') })
    } },
  ])
}

// ---------- Stashes ----------

export async function stash(paths: string[] = []) {
  const v = await ask({
    title: paths.length ? t(`${paths.length} dosyayı stash’e al`, `Stash ${paths.length} files`) : t('Değişiklikleri stash’e al', 'Stash changes'),
    fields: [
      { key: 'message', label: t('Not', 'Note'), optional: true, placeholder: t('Ne üzerinde çalışıyordun?', 'What were you working on?') },
      { key: 'untracked', label: t('Yeni dosyaları da al', 'Include new files'), type: 'check', value: true },
    ],
    confirm: t('Stash’e al', 'Stash'),
  })
  if (v) await run({ do: 'stash-push', message: v.message || null, untracked: v.untracked, paths }, { label: t('Stash’e alınıyor', 'Stashing'), done: t('Stash’e alındı', 'Stashed'), undo: false })
}
export const applyStash = (s: Stash, pop: boolean) =>
  run({ do: 'stash-apply', sha: s.sha, pop }, { label: t('Stash uygulanıyor', 'Applying stash'), done: t('Stash uygulandı', 'Stash applied'), undo: false })
export function stashMenu(e: MouseEvent, s: Stash) {
  openMenu(e, [
    { label: t('Uygula ve listeden çıkar (pop)', 'Apply and remove (pop)'), run: () => void applyStash(s, true) },
    { label: t('Uygula, listede kalsın', 'Apply and keep'), run: () => void applyStash(s, false) },
    { label: t('Bundan dal oluştur…', 'Create branch from it…'), run: async () => {
      const v = await ask({ title: t('Stash’ten dal oluştur', 'Branch from stash'), fields: [{ key: 'name', label: t('Dal adı', 'Branch name') }], confirm: t('Dal oluştur', 'Create branch') })
      if (v) await run({ do: 'stash-branch', sha: s.sha, name: v.name }, { label: t('Dal oluşturuluyor', 'Creating branch'), undo: false })
    } },
    '-',
    { label: t('Sil…', 'Delete…'), danger: true, run: async () => {
      const v = await ask({ title: t('Stash silinsin mi?', 'Delete this stash?'), body: s.message, confirm: t('Stash’i sil', 'Delete stash'), danger: true })
      if (v) await run({ do: 'stash-drop', sha: s.sha }, { label: t('Stash siliniyor', 'Deleting stash'), done: t('Stash silindi', 'Stash deleted'), undo: false })
    } },
  ])
}

// ---------- Remotes, worktrees, submodules ----------

export async function editRemote(r?: Remote) {
  const v = await ask({
    title: r ? t(`${r.name} uzak deposunu düzenle`, `Edit remote ${r.name}`) : t('Uzak depo ekle', 'Add remote'),
    fields: [{ key: 'name', label: t('Ad', 'Name'), value: r?.name ?? (app.snap!.remotes.length ? '' : 'origin') }, { key: 'url', label: 'URL', value: r?.url }],
    confirm: r ? t('Kaydet', 'Save') : t('Ekle', 'Add'),
  })
  if (!v) return
  await run(r ? { do: 'remote-edit', name: r.name, newName: v.name, url: v.url } : { do: 'remote-add', name: v.name, url: v.url }, { label: t('Uzak depo kaydediliyor', 'Saving remote'), undo: false })
}
export function remoteMenu(e: MouseEvent, r: Remote) {
  openMenu(e, [
    { label: 'Fetch', run: () => void run({ do: 'fetch', remote: r.name, prune: true }, { label: t(`${r.name} fetch ediliyor`, `Fetching ${r.name}`), done: t(`${r.name} güncel`, `${r.name} is up to date`) }) },
    { label: t('Düzenle…', 'Edit…'), run: () => void editRemote(r) },
    { label: t('URL’yi kopyala', 'Copy URL'), run: () => void copied(r.url) },
    '-',
    { label: t('Kaldır…', 'Remove…'), danger: true, run: async () => {
      const v = await ask({ title: t(`${r.name} kaldırılsın mı?`, `Remove ${r.name}?`), body: t('Yalnızca bu bilgisayardaki bağlantı kaldırılır, uzaktaki depo silinmez.', 'Only the link on this computer is removed. The remote repository is not touched.'), confirm: t('Uzak depoyu kaldır', 'Remove remote'), danger: true })
      if (v) await run({ do: 'remote-remove', name: r.name }, { label: t('Kaldırılıyor', 'Removing'), undo: false })
    } },
  ])
}
export async function addWorktree(branch?: string) {
  const root = app.snap!.path
  const v = await ask({
    title: t('Worktree ekle', 'Add worktree'),
    body: t('Aynı deponun başka bir dalını ayrı bir klasörde açar.', 'Opens another branch of this repository in its own folder.'),
    fields: [
      { key: 'branch', label: t('Dal', 'Branch'), value: branch ?? '' },
      { key: 'create', label: t('Bu adla yeni dal oluştur', 'Create a new branch with this name'), type: 'check', value: !branch },
      { key: 'path', label: t('Klasör', 'Folder'), value: branch ? `${root}-${branch.replaceAll('/', '-')}` : `${root}-worktree` },
    ],
    confirm: t('Worktree ekle', 'Add worktree'),
  })
  if (v) {
    const r = await run({ do: 'worktree-add', path: v.path, branch: v.branch, create: v.create }, { label: t('Worktree ekleniyor', 'Adding worktree'), undo: false })
    if (r) toast('ok', t('Worktree hazır', 'Worktree ready'), v.path, { label: t('Aç', 'Open'), run: () => void addPath(v.path) })
  }
}
export function worktreeMenu(e: MouseEvent, w: Worktree) {
  openMenu(e, [
    { label: t('Burada aç', 'Open here'), disabled: w.current, run: () => void addPath(w.path) },
    ...openExternally(w.path),
    '-',
    { label: t('Kaldır…', 'Remove…'), danger: true, disabled: w.main || w.current, run: async () => {
      const v = await ask({ title: t('Worktree kaldırılsın mı?', 'Remove this worktree?'), body: w.path, fields: [{ key: 'force', label: t('Commit edilmemiş değişiklikler olsa da kaldır', 'Remove even with uncommitted changes'), type: 'check', value: false }], confirm: t('Worktree’yi kaldır', 'Remove worktree'), danger: true })
      if (v) await run({ do: 'worktree-remove', path: w.path, force: v.force }, { label: t('Kaldırılıyor', 'Removing'), undo: false })
    } },
  ])
}
export async function addSubmodule() {
  const v = await ask({ title: t('Submodule ekle', 'Add submodule'), fields: [{ key: 'url', label: 'URL' }, { key: 'path', label: t('Depo içindeki klasör', 'Folder inside the repository') }], confirm: t('Ekle', 'Add') })
  if (v) await run({ do: 'submodule-add', url: v.url, path: v.path }, { label: t('Submodule ekleniyor', 'Adding submodule'), undo: false })
}
export const updateSubmodules = (path: string | null) => run({ do: 'submodule-update', path }, { label: t('Submodule güncelleniyor', 'Updating submodule'), done: t('Submodule güncel', 'Submodule updated'), undo: false })
export function submoduleMenu(e: MouseEvent, s: Submodule) {
  const p = join(app.snap!.path, s.path)
  openMenu(e, [
    { label: t('Burada aç', 'Open here'), disabled: s.state === 'uninitialized', run: () => void go({ kind: 'repo', path: p }) },
    { label: s.state === 'uninitialized' ? t('İndir (init)', 'Initialise') : t('Güncelle', 'Update'), run: () => void updateSubmodules(s.path) },
    ...openExternally(p),
  ])
}

// ---------- Files in the working tree ----------

export const stage = (paths: string[]) => run({ do: 'stage', paths }, { label: t('Hazırlanıyor', 'Staging'), undo: false })
export const unstage = (paths: string[]) => run({ do: 'unstage', paths }, { label: t('Geri çekiliyor', 'Unstaging'), undo: false })
export async function discard(files: FileStatus[]) {
  const tracked = files.filter((f) => f.work !== '?').map((f) => f.path)
  const untracked = files.filter((f) => f.work === '?').map((f) => f.path)
  const v = await ask({
    title: files.length === 1 ? t(`${base(files[0].path)} değişiklikleri atılsın mı?`, `Discard changes in ${base(files[0].path)}?`) : t(`${files.length} dosyadaki değişiklikler atılsın mı?`, `Discard changes in ${files.length} files?`),
    body: [tracked.length ? t('Değişiklikler geri getirilemez.', 'This cannot be undone.') : '', untracked.length ? t('Yeni dosyalar çöp kutusuna taşınır.', 'New files are moved to the trash.') : ''].filter(Boolean).join(' '),
    confirm: t('Değişiklikleri at', 'Discard changes'),
    danger: true,
  })
  if (v) await run({ do: 'discard', tracked, untracked }, { label: t('Değişiklikler atılıyor', 'Discarding'), undo: false })
}
export function fileMenu(e: MouseEvent, f: FileStatus, staged: boolean, group: FileStatus[]) {
  const many = group.length > 1 && group.includes(f) ? group : [f]
  const paths = many.map((x) => x.path)
  const ext = f.path.includes('.') ? f.path.slice(f.path.lastIndexOf('.')) : ''
  const ignore = (pattern: string) => void run({ do: 'ignore', pattern }, { label: '.gitignore', done: t(`${pattern} yok sayılıyor`, `Ignoring ${pattern}`), undo: false })
  openMenu(e, [
    staged ? { label: t('Hazırdan çıkar (unstage)', 'Unstage'), run: () => void unstage(paths) } : { label: t('Hazırla (stage)', 'Stage'), run: () => void stage(paths) },
    { label: t('Stash’e al…', 'Stash…'), run: () => void stash(paths) },
    { label: t('Değişiklikleri at…', 'Discard changes…'), danger: true, disabled: staged, run: () => void discard(many) },
    '-',
    { label: t('Yok say (.gitignore)', 'Ignore (.gitignore)'), disabled: f.work !== '?', sub: [
      { label: `/${f.path}`, run: () => ignore('/' + f.path) },
      ...(dirOf(f.path) ? [{ label: `/${dirOf(f.path)}/`, run: () => ignore(`/${dirOf(f.path)}/`) }] : []),
      ...(ext ? [{ label: `*${ext}`, run: () => ignore('*' + ext) }] : []),
    ] },
    ...(ext ? [{ label: t(`*${ext} dosyalarını LFS ile izle`, `Track *${ext} with LFS`), run: () => void run({ do: 'lfs-track', pattern: '*' + ext }, { label: 'LFS', undo: false }) }] : []),
    '-',
    ...fileViews(f.path, null, f.work === '?'),
    ...openExternally(join(app.snap!.path, f.path)).filter((_, i) => i !== 1),
  ])
}
export const fileViews = (file: string, rev: string | null = null, isNew = false): MenuItem[] => [
  { label: t('Dosya geçmişi', 'File history'), disabled: isNew, run: () => void (app.center = { kind: 'file', path: repo(), file, rev, mode: 'history' }) },
  { label: 'Blame', disabled: isNew, run: () => void (app.center = { kind: 'file', path: repo(), file, rev, mode: 'blame' }) },
]

// ---------- Pull requests ----------

export async function loadPulls() {
  const p = repo()
  app.pullError = null
  try {
    const list = await api<typeof app.pulls>('pr', { path: p, action: { do: 'list', state: app.pullState } })
    if (app.place?.path === p) app.pulls = list
  } catch (e) {
    if (app.place?.path === p) {
      app.pullError = e as typeof app.pullError
      app.pulls = []
    }
  }
}
export async function openPull(number: number) {
  const p = repo()
  app.tab = 'pulls'
  if (app.pull?.number !== number) app.pull = null
  try {
    const d = await api<typeof app.pull>('pr', { path: p, action: { do: 'view', number } })
    if (app.place?.path === p) app.pull = d
  } catch (e) {
    fail(e)
  }
}
export async function pullAction(action: Record<string, unknown>, label: string, done: string): Promise<boolean> {
  try {
    await withBusy(label, true, (op) => api('pr', { path: repo(), action, op }))
    toast('ok', done)
    if (typeof action.number === 'number') await openPull(action.number)
    void loadPulls()
    return true
  } catch (e) {
    fail(e)
    return false
  }
}
export async function createPull(head = cur() ?? '', target?: string) {
  const s = app.snap!
  const b = s.branches.find((x) => x.name === head)
  const names = [...new Set(s.remoteBranches.map((x) => x.name))]
  const main = target ?? ['main', 'master', 'develop'].find((n) => names.includes(n) && n !== head) ?? names.find((n) => n !== head)
  if (!main) return toast('info', t('Hedef olacak başka bir uzak dal yok', 'There is no other remote branch to target'), t('Önce ana dalı push et.', 'Push your main branch first.'))
  const remote = s.remoteBranches.find((x) => x.name === main)!.remote
  let title = b?.subject ?? head
  let body = ''
  try {
    const c = await api<{ ahead: Commit[] }>('compare', { path: s.path, a: `${remote}/${main}`, b: head })
    if (c.ahead.length === 1) title = c.ahead[0].subject
    else if (c.ahead.length) {
      title = head.replace(/^.*\//, '').replace(/[-_]+/g, ' ')
      body = c.ahead.map((x) => `- ${x.subject}`).reverse().join('\n')
    }
  } catch {
    // The form still works with the defaults above.
  }
  const v = await ask({
    title: t('Pull request aç', 'Open a pull request'),
    body: b && (!b.upstream || b.gone || b.ahead) ? t(`${head} önce push edilecek.`, `${head} will be pushed first.`) : undefined,
    fields: [
      { key: 'base', label: t(`${head} şuraya birleşsin`, `Merge ${head} into`), type: 'select', value: main, options: names.filter((n) => n !== head).map((n) => ({ value: n, label: n })) },
      { key: 'title', label: t('Başlık', 'Title'), value: title },
      { key: 'body', label: t('Açıklama', 'Description'), type: 'area', value: body, optional: true },
      { key: 'draft', label: t('Taslak olarak aç', 'Open as draft'), type: 'check', value: false },
    ],
    confirm: t('Pull request aç', 'Open pull request'),
  })
  if (!v) return
  if (b && (!b.upstream || b.gone || b.ahead) && !(await push({ branch: head }))) return
  try {
    const url = await withBusy(t('Pull request açılıyor', 'Opening pull request'), true, (op) => api<string>('pr', { path: s.path, op, action: { do: 'create', title: v.title, body: v.body ?? '', base: v.base, head, draft: v.draft } }))
    toast('ok', t('Pull request açıldı', 'Pull request opened'), url, { label: t('Tarayıcıda aç', 'Open in browser'), run: () => void openUrl(url) })
    app.pullState = 'open'
    await loadPulls()
    const n = Number(url.match(/\/pull\/(\d+)/)?.[1])
    if (n) await openPull(n)
  } catch (e) {
    fail(e)
  }
}

export const showWip = () => {
  app.tab = 'graph'
  app.center = null
  void select('wip')
}
