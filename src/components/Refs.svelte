<script lang="ts">
  import { app, openMenu, reveal, save, select, t, toggleHidden } from '../lib/store.svelte'
  import {
    addSubmodule, addWorktree, branchMenu, checkout, dropMenu, editRemote, newBranch, newTag, remoteBranchMenu, remoteMenu, stash, stashMenu, submoduleMenu, tagMenu, updateSubmodules, worktreeMenu, openPull,
  } from '../lib/actions'
  import { base, stashName } from '../lib/util'
  import { ChevronRight, Plus, Folder, EyeOff } from '@lucide/svelte'
  import type { Snippet } from 'svelte'

  const s = $derived(app.snap!)
  let filter = $state('')
  const q = $derived(filter.trim().toLocaleLowerCase())
  const match = (n: string) => !q || n.toLocaleLowerCase().includes(q)
  const open = $derived(new Set(app.cfg.settings.open))
  const hidden = $derived(app.cfg.settings.hidden[s.path] ?? [])
  const SHUT = ['tags', 'worktrees', 'submodules']
  // "open" stores departures from each section's default.
  const isOpen = (id: string) => (!!q ? true : SHUT.includes(id) !== !open.has(id))
  function toggle(id: string) {
    const c = app.cfg.settings
    c.open = c.open.includes(id) ? c.open.filter((x) => x !== id) : [...c.open, id]
    save()
  }

  /** Groups names like feature/login under a "feature" folder. */
  type Leaf<T> = { name: string; item: T }
  function group<T>(items: T[], name: (x: T) => string): { folder: string | null; items: Leaf<T>[] }[] {
    const m = new Map<string | null, Leaf<T>[]>([[null, []]])
    for (const x of items) {
      const n = name(x)
      const i = n.lastIndexOf('/')
      const k = i > 0 ? n.slice(0, i) : null
      if (!m.has(k)) m.set(k, [])
      m.get(k)!.push({ name: i > 0 ? n.slice(i + 1) : n, item: x })
    }
    return [...m].filter(([, v]) => v.length).map(([folder, items]) => ({ folder, items }))
  }
  const locals = $derived(group([...s.branches].filter((b) => match(b.name)).sort((a, b) => Number(b.current) - Number(a.current) || a.name.localeCompare(b.name)), (b) => b.name))
  const tags = $derived(s.tags.filter((x) => match(x.name)))
  let allTags = $state(false)
  /** Rows drawn per group; the filter reaches the rest. */
  const CAP = 150

  let over = $state('')
  const drag = (name: string) => ({
    draggable: true,
    ondragstart: (e: DragEvent) => { e.dataTransfer!.setData('text/x-branch', name); e.dataTransfer!.effectAllowed = 'move' },
    ondragover: (e: DragEvent) => { if (e.dataTransfer!.types.includes('text/x-branch')) { e.preventDefault(); over = name } },
    ondragleave: () => (over = ''),
    ondrop: (e: DragEvent) => { over = ''; dropMenu(e, e.dataTransfer!.getData('text/x-branch'), name) },
  })
  const enter = (f: () => void) => (e: KeyboardEvent) => { if (e.key === 'Enter') f() }
</script>

{#snippet section(id: string, title: string, count: number, add: ((e: MouseEvent) => void) | null, body: Snippet)}
  <div class="sec">
    <div class="head">
      <button class="name" aria-expanded={isOpen(id)} onclick={() => toggle(id)}><span class="tw" class:open={isOpen(id)}><ChevronRight size={12} /></span>{title}<span class="faint">{count || ''}</span></button>
      {#if add}<button class="icon plus" aria-label={t(`${title}: ekle`, `Add ${title}`)} onclick={add}><Plus size={14} /></button>{/if}
    </div>
    {#if isOpen(id)}{@render body()}{/if}
  </div>
{/snippet}
{#snippet folder(id: string, name: string)}
  <button class="row dir" onclick={() => toggle(id)}><span class="tw" class:open={isOpen(id)}><ChevronRight size={11} /></span><Folder size={12} /><span class="cut">{name}</span></button>
{/snippet}
{#snippet eye(ref: string)}
  {#if hidden.includes(ref)}<button class="eye" title={t('Grafikte göster', 'Show in graph')} onclick={(e) => { e.stopPropagation(); void toggleHidden(ref) }}><EyeOff size={12} /></button>{/if}
{/snippet}

<div class="refs">
  <input class="input filter" bind:value={filter} placeholder={t('Dal, tag, stash ara', 'Filter branches, tags, stashes')} />
  <div class="scroll">
    {#snippet local()}
      {#each locals as g (g.folder)}
        {#if g.folder}{@render folder('l:' + g.folder, g.folder)}{/if}
        {#if !g.folder || isOpen('l:' + g.folder)}
          {#each g.items.slice(0, CAP) as { name, item: b } (b.name)}
            <div class="row" class:in={g.folder} class:current={b.current} class:over={over === b.name} role="button" tabindex="0" title={b.subject} {...drag(b.name)}
              onclick={() => reveal(b.sha)} ondblclick={() => b.current || checkout(b.name, 'branch')} oncontextmenu={(e) => branchMenu(e, b)} onkeydown={enter(() => reveal(b.sha))}>
              <span class="dot"></span><span class="cut grow">{name}</span>
              {@render eye(`refs/heads/${b.name}`)}
              {#if b.gone}<small class="faint">{t('uzağı silinmiş', 'remote gone')}</small>{/if}
              {#if b.behind}<small>↓{b.behind}</small>{/if}{#if b.ahead}<small>↑{b.ahead}</small>{/if}
            </div>
          {/each}
          {#if g.items.length > CAP}<p class="none">{t(`${g.items.length - CAP} dal daha var, bulmak için yukarıdan ara.`, `${g.items.length - CAP} more. Use the filter above to find them.`)}</p>{/if}
        {/if}
      {/each}
    {/snippet}
    {@render section('local', t('Dallar', 'Branches'), s.branches.length, () => newBranch(), local)}

    {#snippet remotes()}
      {#each s.remotes as r (r.name)}
        {@const list = group(s.remoteBranches.filter((b) => b.remote === r.name && match(`${r.name}/${b.name}`)), (b) => b.name)}
        <div class="row dir" role="button" tabindex="0" title={r.url} onclick={() => toggle('r:' + r.name)} onkeydown={enter(() => toggle('r:' + r.name))} oncontextmenu={(e) => remoteMenu(e, r)}>
          <span class="tw" class:open={isOpen('r:' + r.name)}><ChevronRight size={11} /></span><span class="cut">{r.name}</span>
        </div>
        {#if isOpen('r:' + r.name)}
          {#each list as g (g.folder)}
            {#each g.items.slice(0, CAP) as { item: b } (b.name)}
              {@const full = `${r.name}/${b.name}`}
              <div class="row in" class:over={over === full} role="button" tabindex="0" title={full} {...drag(full)} onclick={() => reveal(b.sha)} ondblclick={() => checkout(full, 'remote')} oncontextmenu={(e) => remoteBranchMenu(e, b)} onkeydown={enter(() => reveal(b.sha))}>
                <span class="dot"></span><span class="cut grow">{b.name}</span>{@render eye(`refs/remotes/${full}`)}
              </div>
            {/each}
            {#if g.items.length > CAP}<p class="none">{t(`${g.items.length - CAP} dal daha var, bulmak için yukarıdan ara.`, `${g.items.length - CAP} more. Use the filter above to find them.`)}</p>{/if}
          {/each}
        {/if}
      {:else}<p class="none">{t('Uzak depo yok. + ile ekle ya da Push ile GitHub’da yayınla.', 'No remotes. Add one with +, or press Push to publish to GitHub.')}</p>{/each}
    {/snippet}
    {@render section('remote', t('Uzak depolar', 'Remotes'), s.remotes.length, () => editRemote(), remotes)}

    {#if app.pulls?.length}
      {#snippet pulls()}
        {#each app.pulls!.filter((p) => match(p.title) || match('#' + p.number)) as p (p.number)}
          <button class="row in" onclick={() => openPull(p.number)} title={p.title}><span class="faint">#{p.number}</span><span class="cut grow">{p.title}</span></button>
        {/each}
      {/snippet}
      {@render section('prs', t('Pull request’ler', 'Pull requests'), app.pulls.length, null, pulls)}
    {/if}

    {#snippet stashes()}
      {#each s.stashes.filter((x) => match(x.message)) as x (x.sha)}
        <div class="row in" class:sel={app.selected === x.sha} role="button" tabindex="0" title={x.message} onclick={() => { app.tab = 'graph'; app.center = null; void select(x.sha) }} oncontextmenu={(e) => stashMenu(e, x)} onkeydown={enter(() => select(x.sha))}><span class="cut grow">{stashName(x)}</span></div>
      {/each}
    {/snippet}
    {@render section('stashes', 'Stash', s.stashes.length, s.status.files.length ? () => stash() : null, stashes)}

    {#snippet tagList()}
      {#each allTags || q ? tags : tags.slice(0, 30) as x (x.name)}
        <div class="row in" role="button" tabindex="0" title={x.subject} onclick={() => reveal(x.sha)} oncontextmenu={(e) => tagMenu(e, x)} onkeydown={enter(() => reveal(x.sha))}><span class="cut grow">{x.name}</span></div>
      {/each}
      {#if !allTags && !q && tags.length > 30}<button class="row in faint" onclick={() => (allTags = true)}>{t(`${tags.length - 30} tag daha göster`, `Show ${tags.length - 30} more`)}</button>{/if}
    {/snippet}
    {@render section('tags', t('Tag’ler', 'Tags'), s.tags.length, () => newTag(), tagList)}

    {#snippet worktrees()}
      {#each s.worktrees as w (w.path)}
        <div class="row in" class:current={w.current} role="button" tabindex="0" title={w.path} ondblclick={(e) => worktreeMenu(e, w)} oncontextmenu={(e) => worktreeMenu(e, w)} onkeydown={enter(() => w.sha && reveal(w.sha))} onclick={() => w.sha && reveal(w.sha)}><span class="cut grow">{base(w.path)}</span><small class="faint cut">{w.branch ?? 'detached'}</small></div>
      {/each}
    {/snippet}
    {@render section('worktrees', 'Worktree', s.worktrees.length, () => addWorktree(), worktrees)}

    {#snippet submodules()}
      {#each s.submodules as m (m.path)}
        <div class="row in" role="button" tabindex="0" title={m.path} oncontextmenu={(e) => submoduleMenu(e, m)} onclick={(e) => submoduleMenu(e, m)} onkeydown={() => {}}><span class="cut grow">{m.path}</span>{#if m.state !== 'ok'}<small class="faint">{m.state === 'uninitialized' ? t('indirilmemiş', 'not initialised') : t('farklı commit', 'different commit')}</small>{/if}</div>
      {/each}
    {/snippet}
    {@render section('submodules', 'Submodule', s.submodules.length, (e) => openMenu(e, [{ label: t('Submodule ekle…', 'Add submodule…'), run: () => void addSubmodule() }, { label: t('Tümünü güncelle', 'Update all'), disabled: !s.submodules.length, run: () => void updateSubmodules(null) }]), submodules)}
  </div>
</div>

<style>
  .refs { display: flex; flex-direction: column; height: 100%; padding-top: 10px; }
  .filter { width: auto; height: 26px; margin: 0 10px 6px; font-size: 12px; flex: none; }
  .scroll { flex: 1; overflow-y: auto; padding: 0 6px 12px; }
  .sec { margin-bottom: 4px; }
  .head { display: flex; align-items: center; height: 26px; }
  .name { display: flex; align-items: center; gap: 5px; flex: 1; height: 100%; padding-left: 4px; font-weight: 650; color: var(--mute); }
  .name:hover { color: var(--text); }
  .name .faint { font-weight: 400; }
  .plus { width: 22px; height: 22px; color: var(--faint); }
  .tw { display: grid; color: var(--faint); }
  .tw.open :global(svg) { transform: rotate(90deg); }
  .row { display: flex; align-items: center; gap: 6px; width: 100%; height: 25px; padding: 0 8px 0 12px; border-radius: 5px; }
  .row:hover { background: var(--bg3); }
  .row.in { padding-left: 24px; }
  .row small { color: var(--mute); font-variant-numeric: tabular-nums; }
  .dir { color: var(--mute); }
  .dot { width: 7px; height: 7px; border: 1.5px solid var(--faint); border-radius: 50%; flex: none; }
  .current { font-weight: 650; }
  .current .dot { background: var(--signal); border-color: var(--signal); box-shadow: 0 0 0 2px color-mix(in srgb, var(--signal) 30%, transparent); }
  .over { outline: 2px solid var(--signal); outline-offset: -2px; }
  .sel { background: var(--bg4); }
  .none { padding: 4px 12px 6px 24px; color: var(--faint); font-size: 12px; }
  .eye { color: var(--faint); display: grid; }
</style>
