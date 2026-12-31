<script lang="ts">
  import { app, bulkPaths, go, isNode, openMenu, removeEntry, rescan, save, t } from '../lib/store.svelte'
  import { bulk, cloneRepo, initRepo, openExternally, openFolder } from '../lib/actions'
  import { base } from '../lib/util'
  import { ChevronRight, Folder, FolderOpen, FolderGit2, GitBranch, Plus, RefreshCw, TriangleAlert } from '@lucide/svelte'
  import type { Node } from '../lib/types'

  let filter = $state('')
  type Row = { path: string; name: string; repo: boolean; depth: number; parent: boolean; open: boolean; top: boolean; state?: 'loading' | string }

  const closed = $derived(new Set(app.cfg.settings.closed))
  const rows = $derived.by(() => {
    const out: Row[] = []
    const q = filter.trim().toLocaleLowerCase()
    const hit = (n: Node): boolean => n.name.toLocaleLowerCase().includes(q) || n.children.some(hit)
    const walk = (n: Node, depth: number, top: boolean) => {
      if (q && !hit(n)) return
      const open = !!q || !closed.has(n.path)
      out.push({ path: n.path, name: n.name, repo: n.repo, depth, parent: n.children.length > 0, open, top })
      if (open) n.children.forEach((c) => walk(c, depth + 1, false))
    }
    for (const e of app.ws?.entries ?? []) {
      const n = app.trees[e.path]
      if (e.kind === 'folder' && isNode(n)) walk(n, 0, true)
      else if (!q || base(e.path).toLocaleLowerCase().includes(q))
        out.push({ path: e.path, name: base(e.path), repo: e.kind === 'repo', depth: 0, parent: false, open: false, top: true, state: e.kind === 'folder' ? (n ? (n as { error: string }).error : 'loading') : undefined })
    }
    return out
  })
  const names = $derived(rows.reduce((m, r) => m.set(r.name, (m.get(r.name) ?? 0) + 1), new Map<string, number>()))

  function toggle(path: string) {
    const s = app.cfg.settings
    s.closed = s.closed.includes(path) ? s.closed.filter((p) => p !== path) : [...s.closed, path]
    save()
  }
  const add = (e: MouseEvent) =>
    openMenu(e, [
      { label: t('Depo veya klasör ekle…', 'Add repository or folder…'), run: openFolder, hint: '⌘O' },
      { label: t('Klonla…', 'Clone…'), run: () => void cloneRepo() },
      { label: t('Yeni depo oluştur…', 'Create new repository…'), run: initRepo },
    ], e.currentTarget as HTMLElement)

  function menu(e: MouseEvent, r: Row) {
    const paths = bulkPaths(r.path)
    openMenu(e, [
      ...(r.repo ? [{ label: t('Depoyu aç', 'Open repository'), run: () => void go({ kind: 'repo', path: r.path }) }] : []),
      { label: t('Dosyalara göz at', 'Browse files'), run: () => void go({ kind: 'folder', path: r.path }) },
      ...(paths.length > 1 ? ['-' as const,
        { label: t(`${paths.length} depoyu fetch et`, `Fetch ${paths.length} repositories`), run: () => void bulk('fetch', paths) },
        { label: t(`${paths.length} depoyu pull et`, `Pull ${paths.length} repositories`), run: () => void bulk('pull', paths) },
      ] : []),
      '-',
      ...openExternally(r.path),
      ...(r.top ? ['-' as const, { label: t('Workspace’ten çıkar', 'Remove from workspace'), run: () => void removeEntry(r.path) }] : []),
    ])
  }
</script>

<section>
  <header>
    <button class="title cut" onclick={() => (app.settings = 'workspace')} title={t('Workspace ayarları', 'Workspace settings')}>{app.ws?.name ?? ''}</button>
    <button class="icon" title={t('Klasörleri yeniden tara', 'Rescan folders')} onclick={rescan}><RefreshCw size={14} /></button>
    <button class="icon" title={t('Ekle', 'Add')} onclick={add}><Plus size={16} /></button>
  </header>
  {#if (app.ws?.entries.length ?? 0) > 0}
    <input class="input filter" bind:value={filter} placeholder={t('Depo ara', 'Filter repositories')} />
  {/if}
  <div class="list" role="tree">
    {#each rows as r (r.path)}
      {@const s = app.sums[r.path]}
      {@const active = app.place?.path === r.path}
      <div class="row" class:active role="treeitem" aria-selected={active} aria-expanded={r.parent ? r.open : undefined} tabindex="0" style:padding-left="{6 + r.depth * 14}px" title={r.path}
        onclick={() => go({ kind: r.repo ? 'repo' : 'folder', path: r.path })} oncontextmenu={(e) => menu(e, r)}
        onkeydown={(e) => { if (e.key === 'Enter') void go({ kind: r.repo ? 'repo' : 'folder', path: r.path }); if (e.key === 'ArrowRight' && !r.open) toggle(r.path); if (e.key === 'ArrowLeft' && r.open && r.parent) toggle(r.path) }}>
        {#if r.parent}
          <button class="twist" class:open={r.open} aria-label={r.open ? t('Kapat', 'Collapse') : t('Aç', 'Expand')} tabindex="-1" onclick={(e) => { e.stopPropagation(); toggle(r.path) }}><ChevronRight size={13} /></button>
        {:else}<span class="twist"></span>{/if}
        <span class="kind" class:repo={r.repo}>{#if r.repo}<FolderGit2 size={15} />{:else if r.open}<FolderOpen size={15} />{:else}<Folder size={15} />{/if}</span>
        <span class="name">
          <span class="cut">{r.name}{#if (names.get(r.name) ?? 0) > 1 && r.top}<small class="faint"> {base(r.path.slice(0, -r.name.length - 1))}</small>{/if}</span>
          {#if r.repo && s?.branch}<small class="branch cut"><GitBranch size={10} />{s.branch}</small>{/if}
        </span>
        {#if r.state === 'loading'}<small class="faint">{t('taranıyor', 'scanning')}</small>
        {:else if r.state || s?.error}<span class="warn" title={r.state || s?.error}><TriangleAlert size={14} /></span>{/if}
        {#if s && r.repo}
          {#if s.behind}<small class="sync">↓{s.behind}</small>{/if}
          {#if s.ahead}<small class="sync">↑{s.ahead}</small>{/if}
          {#if s.conflicts}<span class="count bad">{s.conflicts}</span>{:else if s.changes}<span class="count" title={t(`${s.changes} değişiklik`, `${s.changes} changes`)}>{s.changes}</span>{/if}
        {/if}
      </div>
    {/each}
  </div>
</section>

<style>
  section { display: flex; flex-direction: column; height: 100%; }
  header { display: flex; align-items: center; gap: 2px; padding: 8px 8px 6px 14px; }
  .title { flex: 1; font-weight: 700; font-size: 14px; }
  .filter { width: auto; height: 26px; margin: 0 10px 6px; font-size: 12px; }
  .list { flex: 1; overflow-y: auto; padding: 0 6px 8px; }
  .row { display: flex; align-items: center; gap: 5px; min-height: 28px; padding-right: 8px; border-radius: 6px; }
  .row:hover { background: var(--bg3); }
  .active, .active:hover { background: var(--bg4); }
  .twist { display: grid; place-items: center; width: 15px; height: 20px; flex: none; color: var(--faint); }
  .twist.open :global(svg) { transform: rotate(90deg); }
  .kind { display: grid; flex: none; color: var(--faint); }
  .kind.repo { color: var(--l1); }
  .name { flex: 1; min-width: 0; display: flex; align-items: center; gap: 7px; }
  .name > .cut:first-child { flex: 0 1 auto; }
  .branch { display: inline-flex; align-items: center; gap: 3px; flex: 1 1 30%; color: var(--faint); font-size: 11.5px; }
  .branch :global(svg) { flex: none; }
  .active .branch { color: var(--mute); }
  .sync { color: var(--mute); font-variant-numeric: tabular-nums; }
  .bad { background: var(--del); color: var(--on-lane); }
  .warn { color: var(--l6); display: grid; }
</style>
