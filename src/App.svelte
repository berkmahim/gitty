<script lang="ts">
  import { onMount } from 'svelte'
  import { app, fail, keepCurrent, poll, pull, push, refresh, rescan, save, showUndoKey, start, t } from './lib/store.svelte'
  import { openFolder, showWip, cloneRepo } from './lib/actions'
  import Rail from './components/Rail.svelte'
  import Explorer from './components/Explorer.svelte'
  import Refs from './components/Refs.svelte'
  import Toolbar from './components/Toolbar.svelte'
  import RepoView from './components/RepoView.svelte'
  import FolderView from './components/FolderView.svelte'
  import Overlays from './components/Overlays.svelte'
  import Splitter from './components/Splitter.svelte'

  onMount(() => {
    start().catch(fail)
    return keepCurrent()
  })

  const s = $derived(app.cfg.settings)
  $effect(() => {
    const dark = matchMedia('(prefers-color-scheme: dark)')
    const set = () => (document.documentElement.dataset.theme = s.theme === 'system' ? (dark.matches ? 'dark' : 'light') : s.theme)
    set()
    dark.addEventListener('change', set)
    return () => dark.removeEventListener('change', set)
  })
  $effect(() => {
    document.documentElement.lang = s.lang
    document.body.style.setProperty('zoom', String(s.zoom))
  })

  function key(e: KeyboardEvent) {
    const mod = e.metaKey || e.ctrlKey
    const typing = (e.target as HTMLElement).matches?.('input, textarea, select')
    const k = e.key.toLowerCase()
    if (mod && (k === 'k' || k === 'p') && !e.shiftKey) {
      e.preventDefault()
      app.palette = !app.palette
    } else if (mod && k === 'o') {
      e.preventDefault()
      void openFolder()
    } else if (mod && k === ',') {
      e.preventDefault()
      app.settings = 'app'
    } else if (mod && k === 'r') {
      e.preventDefault()
      void (app.place?.kind === 'repo' ? refresh() : rescan())
    } else if (mod && k === 'z' && !typing && app.place?.kind === 'repo') {
      e.preventDefault()
      showUndoKey(e.shiftKey)
    } else if (mod && e.shiftKey && k === 'l' && app.snap) {
      e.preventDefault()
      void pull()
    } else if (mod && e.shiftKey && k === 'p' && app.snap) {
      e.preventDefault()
      void push()
    } else if (mod && k === 'f' && app.snap) {
      e.preventDefault()
      document.querySelector<HTMLInputElement>('#search')?.focus()
    } else if (mod && ['=', '+', '-', '0'].includes(k)) {
      e.preventDefault()
      s.zoom = k === '0' ? 1 : Math.min(2, Math.max(0.7, Math.round((s.zoom + (k === '-' ? -0.1 : 0.1)) * 10) / 10))
      save()
    } else if (e.key === 'Escape' && !typing && app.center) {
      app.center = null
    } else if (!mod && !typing && k === 'w' && app.wip) showWip()
  }
</script>

<svelte:window onkeydown={key} onvisibilitychange={() => void poll()} />

<div class="frame">
  <Toolbar />
  <div class="body">
    <Rail />
    <aside style:width="{s.sideW}px">
      <div class="top" style:height={app.place?.kind === 'repo' ? `${s.treeH}px` : '100%'}><Explorer /></div>
      {#if app.place?.kind === 'repo'}
        <Splitter vertical value={s.treeH} min={90} max={700} set={(v) => (s.treeH = v)} />
        <div class="refs">{#if app.snap}<Refs />{/if}</div>
      {/if}
    </aside>
    <Splitter value={s.sideW} min={200} max={480} set={(v) => (s.sideW = v)} />
    <main>
      {#if !app.ready}
        <span></span>
      {:else if app.place?.kind === 'repo'}
        <RepoView />
      {:else if app.place?.kind === 'folder'}
        {#key app.place.path}<FolderView />{/key}
      {:else}
        <div class="empty">
          <svg width="132" height="60" viewBox="0 0 132 60" fill="none" stroke-width="4" aria-hidden="true">
            <path d="M6 44H126" stroke="var(--l0)" />
            <path d="M28 44Q38 44 38 34V24Q38 14 48 14H84Q94 14 94 24V34Q94 44 104 44" stroke="var(--l1)" />
            <g fill="var(--bg2)"><circle cx="16" cy="44" r="6" stroke="var(--l0)" /><circle cx="66" cy="14" r="6" stroke="var(--l1)" /><circle cx="66" cy="44" r="6" stroke="var(--l0)" /></g>
            <circle cx="116" cy="44" r="8" fill="var(--l0)" />
          </svg>
          {#if app.ws?.entries.length}
            <h2>{t('Soldan bir depo veya klasör seç', 'Pick a repository or folder on the left')}</h2>
            <p>{t('Hızlıca atlamak için ⌘K / Ctrl+K kullanabilirsin.', 'Press ⌘K / Ctrl+K to jump anywhere.')}</p>
          {:else}
            <h2>{t(`${app.ws?.name} workspace’i boş`, `${app.ws?.name} is empty`)}</h2>
            <p>{t('Tek bir depo ya da içinde birden çok depo olan bir klasör ekle. Klasörün kendisi Git deposu olmasa da altındaki bütün depolar bulunur.', 'Add a single repository, or a folder that holds several. The folder does not have to be a Git repository itself; everything below it is found.')}</p>
          {/if}
          <div class="row">
            <button class="btn primary" onclick={openFolder}>{t('Depo veya klasör ekle', 'Add repository or folder')}</button>
            <button class="btn" onclick={() => cloneRepo()}>{t('Klonla', 'Clone')}</button>
            <button class="btn" onclick={() => (app.settings = 'workspace')}>{t('Workspace’i düzenle', 'Edit workspace')}</button>
          </div>
        </div>
      {/if}
    </main>
  </div>
</div>
<Overlays />

<style>
  .frame { display: flex; flex-direction: column; height: 100%; }
  .body { display: flex; flex: 1; min-height: 0; }
  aside { display: flex; flex-direction: column; flex: none; background: var(--bg1); border-top-left-radius: 8px; overflow: hidden; }
  .top { min-height: 90px; flex: none; max-height: 100%; }
  .refs { flex: 1; min-height: 0; }
  main { flex: 1; min-width: 0; background: var(--bg2); }
</style>
