<script lang="ts">
  import { app, refresh, save, t } from '../lib/store.svelte'
  import { loadPulls } from '../lib/actions'
  import Graph from './Graph.svelte'
  import Splitter from './Splitter.svelte'
  import CommitPanel from './CommitPanel.svelte'
  import WipPanel from './WipPanel.svelte'
  import DiffView from './DiffView.svelte'
  import ConflictView from './ConflictView.svelte'
  import FileView from './FileView.svelte'
  import FolderView from './FolderView.svelte'
  import Pulls from './Pulls.svelte'
  import Reflog from './Reflog.svelte'
  import Operation from './Operation.svelte'
  import type { Tab } from '../lib/store.svelte'

  const s = $derived(app.cfg.settings)
  const tabs = $derived<[Tab, string][]>([['graph', t('Geçmiş', 'History')], ['files', t('Dosyalar', 'Files')], ['pulls', t('Pull request’ler', 'Pull requests')], ['reflog', 'Reflog']])
  $effect(() => {
    if (app.tab === 'pulls' && app.pulls === null && !app.pullError) void loadPulls()
  })
</script>

{#if app.loadError && !app.snap}
  <div class="empty">
    <h2>{t('Depo açılamadı', 'Could not open the repository')}</h2>
    <p class="sel">{app.loadError}</p>
    <div class="row"><button class="btn primary" onclick={() => refresh()}>{t('Yeniden dene', 'Try again')}</button></div>
  </div>
{:else if app.snap}
  <div class="view">
    <Operation />
    <div class="tabs" role="tablist">
      {#each tabs as [id, name] (id)}
        <button role="tab" aria-selected={app.tab === id} class:on={app.tab === id} onclick={() => { app.tab = id; app.center = null }}>{name}{#if id === 'pulls' && app.pulls?.length}<span class="count">{app.pulls.length}</span>{/if}</button>
      {/each}
    </div>
    <div class="body">
      {#if app.tab === 'files'}
        {#key app.snap.path}<FolderView root={app.snap.path} />{/key}
      {:else if app.tab === 'pulls'}
        <Pulls />
      {:else if app.tab === 'reflog'}
        <Reflog />
      {:else}
        <div class="center">
          {#if app.center?.kind === 'diff'}<DiffView />
          {:else if app.center?.kind === 'conflict'}{#key app.center.file}<ConflictView file={app.center.file} />{/key}
          {:else if app.center?.kind === 'file'}{#key app.center.file}<FileView />{/key}
          {:else}<Graph />{/if}
        </div>
        {#if app.selected}
          <Splitter reverse value={s.panelW} min={300} max={720} set={(v) => { s.panelW = v; save() }} />
          <aside style:width="{s.panelW}px">
            {#if app.selected === 'wip'}<WipPanel />{:else}<CommitPanel />{/if}
          </aside>
        {/if}
      {/if}
    </div>
  </div>
{/if}

<style>
  .view { display: flex; flex-direction: column; height: 100%; }
  .tabs { display: flex; gap: 2px; padding: 6px 10px 0; flex: none; border-bottom: 1px solid var(--line); }
  .tabs button { display: flex; gap: 6px; align-items: center; height: 30px; padding: 0 12px; color: var(--mute); border-bottom: 2px solid transparent; margin-bottom: -1px; }
  .tabs button:hover { color: var(--text); }
  .tabs .on { color: var(--text); font-weight: 650; border-color: var(--signal); }
  .body { display: flex; flex: 1; min-height: 0; }
  .center { flex: 1; min-width: 0; display: flex; flex-direction: column; container-type: inline-size; }
  aside { flex: none; background: var(--bg1); min-width: 0; max-width: 55%; }
</style>
