<script lang="ts">
  import { api } from '../lib/api'
  import { app, bulkPaths, fail, go, openMenu, t } from '../lib/store.svelte'
  import { bulk, openExternally } from '../lib/actions'
  import { ago, base, bytes, relative, stateClass, stateName } from '../lib/util'
  import { languageOf, paint } from '../lib/highlight'
  import { ArrowUp, File, Folder, FolderGit2, GitBranch, LayoutGrid, List, X } from '@lucide/svelte'
  import type { Item, Listing, Preview } from '../lib/types'

  /** With `root` this browses inside an open repository; otherwise it is the folder explorer. */
  let { root }: { root?: string } = $props()
  const start = $derived(root ?? app.place!.path)
  let path = $state('')
  let l = $state.raw<Listing | null>(null)
  let error = $state('')
  let view = $state<{ item: Item; data: Preview | null } | null>(null)
  let mode = $state<'overview' | 'files' | null>(null)
  $effect(() => { path = start })
  $effect(() => {
    if (!path) return
    void app.snap?.signature
    let on = true
    api<Listing>('list', { path }).then((r) => { if (on) { l = r; error = '' } }, (e) => on && (error = e.message))
    return () => (on = false)
  })

  const repos = $derived(root ? [] : bulkPaths(path))
  const shown = $derived(mode ?? (repos.length > 1 && !l?.repo ? 'overview' : 'files'))
  const behind = $derived(repos.filter((r) => app.sums[r]?.behind).length)
  const dirty = $derived(repos.filter((r) => app.sums[r]?.changes).length)
  const top = $derived(root ?? app.ws?.entries.filter((e) => path.startsWith(e.path)).sort((a, b) => a.path.length - b.path.length)[0]?.path ?? start)
  const crumbs = $derived.by(() => {
    const rel = relative(top, path)
    const s = top.includes('\\') ? '\\' : '/'
    let at = top
    return [{ name: base(top), path: top }, ...(rel ? rel.split('/').map((n) => ({ name: n, path: (at += s + n) })) : [])]
  })

  function open(i: Item) {
    if (i.dir) {
      view = null
      path = i.path
      return
    }
    view = { item: i, data: null }
    api<Preview>('read_file', { path: i.path }).then((data) => { if (view?.item.path === i.path) view = { item: i, data } }, (e) => { view = null; fail(e) })
  }
  const act = (i: Item, m: 'blame' | 'history') => {
    app.tab = 'graph'
    if (!app.selected) app.selected = app.snap!.status.head.sha
    app.center = { kind: 'file', path: root!, file: relative(root!, i.path), rev: null, mode: m }
  }
  const menu = (e: MouseEvent, i: Item) =>
    openMenu(e, [
      ...(i.repo ? [{ label: t('Depoyu aç', 'Open repository'), run: () => void go({ kind: 'repo', path: i.path }) }] : []),
      ...(root && !i.dir ? [{ label: t('Dosya geçmişi', 'File history'), disabled: i.state === '?', run: () => act(i, 'history') }, { label: 'Blame', disabled: i.state === '?', run: () => act(i, 'blame') }] : []),
      ...openExternally(i.path).filter((_, k) => i.dir || k !== 1),
    ])
</script>

<div class="wrap">
  <header>
    <button class="icon" disabled={path === top} title={t('Üst klasör', 'Parent folder')} onclick={() => { view = null; path = l?.parent ?? top }}><ArrowUp size={16} /></button>
    <nav class="cut">{#each crumbs as c, i (c.path)}{#if i}<span class="faint">/</span>{/if}<button class:here={c.path === path} onclick={() => { view = null; path = c.path }}>{c.name}</button>{/each}</nav>
    <span class="grow"></span>
    {#if l?.repo && !root}<button class="btn small primary" onclick={() => go({ kind: 'repo', path: l!.repo! })}>{t(`${base(l.repo)} deposunu aç`, `Open ${base(l.repo)}`)}</button>{/if}
    {#if repos.length > 1}
      <button class="btn small" onclick={() => bulk('fetch', repos)}>{t('Hepsini fetch et', 'Fetch all')}</button>
      <button class="btn small" onclick={() => bulk('pull', repos)}>{t('Hepsini pull et', 'Pull all')}</button>
      <button class="btn small" onclick={() => bulk('push', repos)}>{t('Hepsini push et', 'Push all')}</button>
      <button class="icon" class:on={shown === 'overview'} title={t('Depolar', 'Repositories')} onclick={() => { mode = 'overview'; view = null }}><LayoutGrid size={15} /></button>
      <button class="icon" class:on={shown === 'files'} title={t('Dosyalar', 'Files')} onclick={() => (mode = 'files')}><List size={16} /></button>
    {/if}
  </header>

  {#if error}
    <div class="empty"><h2>{t('Klasör açılamadı', 'Could not open the folder')}</h2><p>{error}</p></div>
  {:else if shown === 'overview'}
    <div class="scroll over">
      <p class="mute sum">{t(`${repos.length} depo, ${dirty} tanesinde commit edilmemiş değişiklik var, ${behind} tanesi uzaktan geride.`, `${repos.length} repositories, ${dirty} with uncommitted changes, ${behind} behind their remote.`)}</p>
      <table>
        <thead><tr><th>{t('Depo', 'Repository')}</th><th>{t('Dal', 'Branch')}</th><th>{t('Durum', 'Status')}</th><th>{t('Son commit', 'Last commit')}</th></tr></thead>
        <tbody>
          {#each repos as r (r)}
            {@const s = app.sums[r]}
            <tr tabindex="0" onclick={() => go({ kind: 'repo', path: r })} onkeydown={(e) => e.key === 'Enter' && go({ kind: 'repo', path: r })} oncontextmenu={(e) => menu(e, { path: r, dir: true, repo: true } as Item)}>
              <td><span class="repo"><FolderGit2 size={18} /><span><strong>{base(r)}</strong>{#if relative(path, r).includes('/')}<br /><small class="faint">{relative(path, r)}</small>{/if}</span></span></td>
              <td>{#if s?.branch}<span class="line"><GitBranch size={13} />{s.branch}</span>{:else if s?.sha}detached {s.sha.slice(0, 7)}{/if}</td>
              <td>
                {#if s?.error}<span class="minus">{s.error}</span>
                {:else if s}<span class="pills">
                  {#if s.conflicts}<b class="minus">{t(`${s.conflicts} çakışma`, `${s.conflicts} conflicts`)}</b>{/if}
                  {#if s.changes}<b class="chg">{t(`${s.changes} değişiklik`, `${s.changes} changes`)}</b>{/if}
                  {#if s.behind}<span>↓{s.behind}</span>{/if}{#if s.ahead}<span>↑{s.ahead}</span>{/if}
                  {#if !s.changes && !s.behind && !s.ahead}<span class="faint">{s.upstream ? t('güncel', 'up to date') : t('temiz, yayınlanmamış', 'clean, not published')}</span>{/if}
                </span>{/if}
              </td>
              <td class="last"><div class="cut">{s?.lastSubject ?? ''}</div><small class="faint">{s?.lastAuthor ?? ''}{s?.lastDate ? `, ${ago(s.lastDate)}` : ''}</small></td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {:else}
    <div class="split">
      <div class="scroll">
        {#each l?.items ?? [] as i (i.path)}
          {@const s = app.sums[i.path]}
          <div class="item" class:on={view?.item.path === i.path} role="button" tabindex="0" onclick={() => open(i)} ondblclick={() => i.repo && go({ kind: 'repo', path: i.path })} oncontextmenu={(e) => menu(e, i)} onkeydown={(e) => e.key === 'Enter' && open(i)}>
            <span class="ic" class:git={i.repo}>{#if i.repo}<FolderGit2 size={16} />{:else if i.dir}<Folder size={16} />{:else}<File size={15} />{/if}</span>
            <span class="cut grow">{i.name}{#if i.link}<small class="faint"> {t('kısayol', 'link')}</small>{/if}</span>
            {#if i.repo && s?.branch}<span class="line mute"><GitBranch size={12} />{s.branch}</span>{/if}
            {#if i.repo && s?.changes}<span class="count">{s.changes}</span>{/if}
            {#if i.repo}<button class="btn small" onclick={(e) => { e.stopPropagation(); void go({ kind: 'repo', path: i.path }) }}>{t('Depoyu aç', 'Open repository')}</button>{/if}
            {#if i.state}<span class="state {stateClass(i.state)}" title={i.dir ? t('İçinde değişiklik var', 'Contains changes') : stateName(i.state)}>{i.dir && i.state !== '!' ? '•' : i.state === '?' ? '+' : i.state}</span>{/if}
            <span class="size faint">{i.dir ? '' : bytes(i.size)}</span><span class="date faint">{ago(i.modified)}</span>
          </div>
        {:else}{#if l}<div class="empty"><p>{t('Bu klasör boş.', 'This folder is empty.')}</p></div>{/if}{/each}
      </div>
      {#if view}
        <div class="preview">
          <div class="ph"><strong class="cut grow">{view.item.name}</strong>
            {#if root && view.item.state !== '?'}<button class="btn small" onclick={() => act(view!.item, 'history')}>{t('Geçmiş', 'History')}</button><button class="btn small" onclick={() => act(view!.item, 'blame')}>Blame</button>{/if}
            <button class="icon" aria-label={t('Önizlemeyi kapat', 'Close preview')} onclick={() => (view = null)}><X size={15} /></button></div>
          <div class="scroll">
            {#if view.data?.kind === 'image'}<div class="empty"><img src={view.data.url} alt={view.item.name} /></div>
            {:else if view.data?.kind === 'binary'}<div class="empty"><p>{t('İkili dosya, içeriği gösterilemiyor.', 'Binary file, contents not shown.')}</p></div>
            {:else if view.data}{@const lang = languageOf(view.item.name)}<div class="code">{#each view.data.text.split('\n').slice(0, 5000) as x, n (n)}<span class="n">{n + 1}</span><code>{@html paint(x, lang)}</code>{/each}</div>
              {#if view.data.truncated}<p class="faint" style:padding="10px">{t('Dosyanın başı gösteriliyor.', 'Showing the start of the file.')}</p>{/if}{/if}
          </div>
        </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .wrap { display: flex; flex-direction: column; height: 100%; width: 100%; min-width: 0; }
  header { display: flex; align-items: center; gap: 6px; height: 44px; padding: 0 12px 0 10px; border-bottom: 1px solid var(--line); flex: none; }
  nav { display: flex; align-items: center; gap: 2px; }
  nav button { padding: 3px 6px; border-radius: 4px; color: var(--mute); }
  nav button:hover { background: var(--bg3); }
  nav .here { color: var(--text); font-weight: 650; }
  .scroll { flex: 1; overflow: auto; min-width: 0; }
  .over { padding: 14px 18px 24px; }
  .sum { margin-bottom: 10px; }
  table { width: 100%; border-collapse: collapse; table-layout: fixed; }
  th { padding: 6px 10px; text-align: left; font-weight: 400; color: var(--faint); border-bottom: 1px solid var(--line); }
  th:nth-child(1) { width: 26%; } th:nth-child(2) { width: 20%; } th:nth-child(3) { width: 22%; }
  td { padding: 9px 10px; border-bottom: 1px solid var(--line); overflow: hidden; }
  tbody tr:hover { background: var(--bg3); }
  .repo { display: flex; align-items: center; gap: 10px; }
  .repo :global(svg), .git { color: var(--l1); flex: none; }
  .repo strong { font-weight: 650; font-size: 14px; }
  .line { display: inline-flex; align-items: center; gap: 5px; }
  .pills { display: flex; flex-wrap: wrap; gap: 4px 10px; }
  .pills b { font-weight: 600; }
  .chg { color: var(--l6); }
  .split { display: flex; flex: 1; min-height: 0; }
  .item { display: flex; align-items: center; gap: 9px; height: 31px; padding: 0 14px; }
  .item:hover { background: var(--bg3); }
  .item.on { background: var(--bg4); }
  .ic { display: grid; width: 18px; color: var(--faint); flex: none; }
  .ic.git { color: var(--l1); }
  .size { width: 62px; text-align: right; flex: none; }
  .date { width: 96px; text-align: right; flex: none; white-space: nowrap; }
  .preview { width: 56%; display: flex; flex-direction: column; border-left: 1px solid var(--line); flex: none; }
  .ph { display: flex; align-items: center; gap: 6px; height: 36px; padding: 0 8px 0 14px; flex: none; }
  .code { display: grid; grid-template-columns: 48px 1fr; min-width: max-content; padding-bottom: 16px; font: 400 12.5px/20px var(--mono); tab-size: 4; }
  .n { padding-right: 10px; text-align: right; color: var(--faint); font-size: 11px; }
  code { font: inherit; white-space: pre; padding-right: 12px; -webkit-user-select: text; user-select: text; }
  img { max-width: 90%; max-height: 60vh; }
</style>
