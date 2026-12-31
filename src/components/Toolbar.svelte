<script lang="ts">
  import { isTauri } from '@tauri-apps/api/core'
  import { app, fetchAll, openMenu, pull, push, refresh, save, search, setSolo, t, undo } from '../lib/store.svelte'
  import { addWorktree, applyPatch, applyStash, checkout, forcePush, newBranch, newTag, openExternally, openUrl, stash, webUrl } from '../lib/actions'
  import { base } from '../lib/util'
  import { Undo2, Redo2, ArrowDownToLine, ArrowUpFromLine, RefreshCw, GitBranchPlus, Archive, ArchiveRestore, ChevronDown, Ellipsis, Search, X, GitBranch } from '@lucide/svelte'

  const mac = isTauri() && navigator.userAgent.includes('Mac')
  const u = $derived(app.place ? app.undo[app.place.path] : undefined)
  const b = $derived(app.branch)
  const repo = $derived(app.place?.kind === 'repo' && !!app.snap)
  let q = $state('')
  $effect(() => { q = app.query })

  const el = (e: MouseEvent) => (e.currentTarget as HTMLElement).closest<HTMLElement>('.split, .crumb, button')!
  const mode = (m: 'merge' | 'rebase' | 'ff-only', label: string) => ({
    label, hint: app.cfg.settings.pull === m ? t('varsayılan', 'default') : '', run: () => { app.cfg.settings.pull = m; save(); void pull(m) },
  })
  const pullMenu = (e: MouseEvent) => openMenu(e, [
    { label: t('Tüm uzak depoları fetch et', 'Fetch all remotes'), run: () => void fetchAll() },
    '-',
    mode('merge', t('Pull (gerekirse merge)', 'Pull (merge if needed)')),
    mode('rebase', 'Pull (rebase)'),
    mode('ff-only', t('Pull (yalnızca ileri sar)', 'Pull (fast-forward only)')),
  ], el(e))
  const pushMenu = (e: MouseEvent) => openMenu(e, [
    { label: 'Push', run: () => void push() },
    { label: t('Tag’lerle birlikte push', 'Push with tags'), run: () => void push({ tags: true }) },
    { label: t('Zorla push…', 'Force push…'), danger: true, run: () => void forcePush() },
  ], el(e))
  const more = (e: MouseEvent) => {
    const url = webUrl()
    openMenu(e, [
      { label: t('Tag ekle…', 'Add tag…'), run: () => void newTag() },
      { label: t('Worktree ekle…', 'Add worktree…'), run: () => void addWorktree() },
      { label: t('Patch uygula…', 'Apply patch…'), run: () => void applyPatch() },
      '-',
      ...openExternally(app.place!.path),
      { label: t('Tarayıcıda aç', 'Open in browser'), disabled: !url, run: () => void openUrl(url!) },
      '-',
      { label: t('Yenile', 'Refresh'), hint: '⌘R', run: () => void refresh() },
      { label: t('Depo ayarları…', 'Repository settings…'), run: () => (app.settings = 'repo') },
    ], el(e))
  }
  const switcher = (e: MouseEvent) => {
    const list = [...(app.snap?.branches ?? [])].sort((x, y) => y.date - x.date).slice(0, 25)
    openMenu(e, [
      ...list.map((x) => ({ label: x.name, hint: x.current ? '✓' : '', run: () => void (x.current || checkout(x.name, 'branch')) })),
      '-',
      { label: t('Yeni dal…', 'New branch…'), run: () => void newBranch() },
    ], el(e))
  }
  let timer: ReturnType<typeof setTimeout>
  function typed() {
    clearTimeout(timer)
    timer = setTimeout(() => search(q), 300)
  }
</script>

<header class:mac data-tauri-drag-region>
  <div class="where" data-tauri-drag-region>
    {#if app.place}
      <strong class="cut" title={app.place.path}>{base(app.place.path)}</strong>
      {#if repo}
        <button class="crumb" onclick={switcher} title={t('Bulunduğun dal', 'Current branch')}>
          <GitBranch size={13} /><span class="cut">{app.snap!.status.head.branch ?? t(`detached ${app.snap!.status.head.sha?.slice(0, 7)}`, `detached ${app.snap!.status.head.sha?.slice(0, 7)}`)}</span><ChevronDown size={12} />
        </button>
        {#if app.solo.length}<button class="btn small" onclick={() => setSolo([])}>{t('Tüm dalları göster', 'Show all branches')}</button>{/if}
      {/if}
    {:else}<strong>Gitty</strong>{/if}
  </div>

  {#if repo}
    <div class="tools">
      <button class="tool" disabled={!u?.back.length} title={u?.back.length ? t(`Geri al: ${u.back.at(-1)!.label}`, `Undo: ${u.back.at(-1)!.label}`) : ''} onclick={() => undo('back')}><Undo2 size={17} />{t('Geri al', 'Undo')}</button>
      <button class="tool" disabled={!u?.forward.length} title={u?.forward.length ? t(`Yinele: ${u.forward.at(-1)!.label}`, `Redo: ${u.forward.at(-1)!.label}`) : ''} onclick={() => undo('forward')}><Redo2 size={17} />{t('Yinele', 'Redo')}</button>
      <i></i>
      <button class="tool" onclick={() => fetchAll()}><RefreshCw size={17} />Fetch</button>
      <span class="split">
        <button class="tool" onclick={() => pull()}><ArrowDownToLine size={17} />Pull{#if b?.behind}<em>{b.behind}</em>{/if}</button><button class="drop" aria-label={t('Pull seçenekleri', 'Pull options')} onclick={pullMenu}><ChevronDown size={12} /></button>
      </span>
      <span class="split">
        <button class="tool" onclick={() => push()}><ArrowUpFromLine size={17} />Push{#if b?.ahead}<em>{b.ahead}</em>{/if}</button><button class="drop" aria-label={t('Push seçenekleri', 'Push options')} onclick={pushMenu}><ChevronDown size={12} /></button>
      </span>
      <i></i>
      <button class="tool" onclick={() => newBranch()}><GitBranchPlus size={17} />{t('Dal', 'Branch')}</button>
      <button class="tool" disabled={!app.snap!.status.files.length} onclick={() => stash()}><Archive size={17} />Stash</button>
      <button class="tool" disabled={!app.snap!.stashes.length} onclick={() => applyStash(app.snap!.stashes[0], true)}><ArchiveRestore size={17} />Pop</button>
      <button class="tool" aria-label={t('Diğer işlemler', 'More actions')} onclick={more}><Ellipsis size={17} />{t('Diğer', 'More')}</button>
    </div>
  {/if}

  <div class="find" data-tauri-drag-region>
    {#if repo}
      <label class="search">
        <Search size={14} />
        <input id="search" bind:value={q} oninput={typed} onkeydown={(e) => { if (e.key === 'Enter') void search(q); if (e.key === 'Escape') { void search(''); e.currentTarget.blur() } }}
          placeholder={t('Commit ara', 'Search commits')} title={t('Mesaj, yazar veya SHA. Dosya için file:ad, kod için code:metin, yazar için author:ad yaz.', 'Message, author or SHA. Use file:name, code:text or author:name to narrow.')} />
        {#if app.query}<button aria-label={t('Aramayı temizle', 'Clear search')} onclick={() => search('')}><X size={13} /></button>{/if}
      </label>
    {/if}
    <button class="btn small key" onclick={() => (app.palette = true)} title={t('Komutlar ve depolar', 'Commands and repositories')}>{navigator.userAgent.includes('Mac') ? '⌘K' : 'Ctrl K'}</button>
  </div>
</header>

<style>
  header { display: flex; align-items: center; gap: 12px; height: 52px; padding: 0 12px 0 16px; flex: none; }
  .mac { padding-left: 88px; }
  .where { display: flex; align-items: center; gap: 8px; flex: 1 1 0; min-width: 120px; }
  .where strong { font-size: 15px; font-weight: 700; flex: 0 1 auto; }
  .crumb { display: flex; align-items: center; gap: 5px; height: 26px; padding: 0 8px; border-radius: 13px; background: var(--signal); color: var(--on-signal); font-weight: 600; min-width: 60px; max-width: 220px; }
  .tools { display: flex; align-items: center; }
  .tools i { width: 1px; height: 22px; margin: 0 6px; background: var(--line); }
  .tool { position: relative; display: grid; justify-items: center; align-content: center; gap: 1px; min-width: 50px; height: 44px; padding: 0 6px; border-radius: 6px; color: var(--mute); font-size: 11px; }
  .tool:hover:not(:disabled), .drop:hover { background: var(--bg3); color: var(--text); }
  .split { display: flex; align-items: center; }
  .split .tool { min-width: 42px; }
  .drop { display: grid; place-items: center; width: 16px; height: 44px; border-radius: 5px; color: var(--faint); }
  em { position: absolute; top: 2px; left: 54%; min-width: 15px; padding: 0 4px; border-radius: 8px; background: var(--signal); color: var(--on-signal); font: 700 10px/15px 'Overpass Variable'; text-align: center; }
  .find { display: flex; align-items: center; justify-content: flex-end; gap: 8px; flex: 1 1 0; min-width: 150px; }
  .search { display: flex; align-items: center; gap: 6px; height: 28px; padding: 0 9px; border-radius: 6px; background: var(--bg2); color: var(--faint); flex: 0 1 220px; min-width: 0; }
  .search:focus-within { outline: 1px solid var(--link); color: var(--text); }
  .search input { flex: 1; min-width: 0; border: 0; background: none; color: var(--text); outline: none; -webkit-user-select: text; user-select: text; }
  .search input::placeholder { color: var(--faint); }
  .key { color: var(--mute); }
  @media (max-width: 1080px) { .tool { min-width: 38px; font-size: 0; } .split .tool { min-width: 34px; } .tools i { margin: 0 3px; } }
</style>
