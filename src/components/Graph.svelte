<script lang="ts">
  import { app, loadMore, rowsOf, scrollTo, select, t } from '../lib/store.svelte'
  import { branchMenu, checkout, commitMenu, dropMenu, remoteBranchMenu, showWip, tagMenu } from '../lib/actions'
  import { track } from '../lib/graph'
  import { ago, full, short, stashName } from '../lib/util'
  import Avatar from './Avatar.svelte'
  import { Archive, Check, Cloud, Monitor, Tag as TagIcon } from '@lucide/svelte'
  import type { Branch, Commit, RemoteBranch, Tag } from '../lib/types'

  const H = 32
  const rows = $derived((void app.snap, app.results ?? rowsOf()))
  const flat = $derived(!!app.results)
  const GAP = $derived(app.graph.lanes > 14 ? 14 : 20)
  const lanes = $derived(Math.min(app.graph.lanes, 22))
  const W = $derived(flat ? 0 : Math.max(56, lanes * GAP + 20))
  const x = (l: number) => 18 + Math.min(l, 22) * GAP

  let box = $state<HTMLElement>()
  let top = $state(0)
  let height = $state(600)
  const from = $derived(Math.max(0, Math.floor(top / H) - 6))
  const to = $derived(Math.min(rows.length, Math.ceil((top + height) / H) + 6))
  const visible = $derived(rows.slice(from, to))

  type Ref = { kind: 'branch' | 'remote' | 'tag'; name: string; label: string; local?: Branch; remotes: RemoteBranch[]; tag?: Tag; current: boolean }
  /** One badge per name: a local branch and its remote twin on the same commit share it. */
  const refs = $derived.by(() => {
    const m = new Map<string, Ref[]>()
    const s = app.snap
    if (!s) return m
    const at = (sha: string) => m.get(sha) ?? (m.set(sha, []), m.get(sha)!)
    for (const b of s.branches) at(b.sha).push({ kind: 'branch', name: b.name, label: b.name, local: b, remotes: [], current: b.current })
    for (const r of s.remoteBranches) {
      const list = at(r.sha)
      const twin = list.find((x) => x.local && (x.local.upstream === `${r.remote}/${r.name}` || x.name === r.name))
      if (twin) twin.remotes.push(r)
      else list.push({ kind: 'remote', name: `${r.remote}/${r.name}`, label: `${r.remote}/${r.name}`, remotes: [r], current: false })
    }
    for (const g of s.tags) at(g.sha).push({ kind: 'tag', name: g.name, label: g.name, tag: g, remotes: [], current: false })
    for (const l of m.values()) l.sort((a, b) => Number(b.current) - Number(a.current) || ['branch', 'remote', 'tag'].indexOf(a.kind) - ['branch', 'remote', 'tag'].indexOf(b.kind))
    return m
  })
  const stashOf = (c: Commit) => app.snap?.stashes.find((s) => s.sha === c.sha)

  const refMenu = (e: MouseEvent, r: Ref) => (r.local ? branchMenu(e, r.local) : r.tag ? tagMenu(e, r.tag) : remoteBranchMenu(e, r.remotes[0]))
  const go = (r: Ref) => r.local ? r.current || checkout(r.name, 'branch') : r.tag ? checkout(r.tag.sha, 'commit') : checkout(r.name, 'remote')

  $effect(() => {
    void scrollTo.n
    const i = rows.findIndex((c) => c.sha === scrollTo.sha)
    if (i >= 0 && box) {
      const y = i * H
      if (y < box.scrollTop + H || y > box.scrollTop + height - 2 * H) box.scrollTop = y - height / 2
    }
  })
  function scrolled() {
    top = box!.scrollTop
    if (!flat && box!.scrollHeight - top - height < 40 * H) void loadMore()
  }
  const pick = (c: Commit, add: boolean) => (c.sha === 'wip' ? showWip() : select(c.sha, add))
  function keys(e: KeyboardEvent) {
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return
    e.preventDefault()
    const i = rows.findIndex((c) => c.sha === app.selected) + (e.key === 'ArrowDown' ? 1 : -1)
    const c = rows[Math.max(0, Math.min(rows.length - 1, i))]
    if (!c) return
    void pick(c, false)
    const y = rows.indexOf(c) * H
    if (y < box!.scrollTop) box!.scrollTop = y
    else if (y + H > box!.scrollTop + height) box!.scrollTop = y + H - height
  }
  let over = $state('')
</script>

{#snippet badge(r: Ref, c: number)}
  <span class="badge {r.kind}" class:current={r.current} class:over={over === r.name} style:--c="var(--l{c})" role="button" tabindex="-1" title={r.label} draggable={r.kind !== 'tag'}
    ondragstart={(e) => { e.dataTransfer!.setData('text/x-branch', r.name); e.dataTransfer!.effectAllowed = 'move' }}
    ondragover={(e) => { if (r.kind !== 'tag' && e.dataTransfer!.types.includes('text/x-branch')) { e.preventDefault(); over = r.name } }}
    ondragleave={() => (over = '')}
    ondrop={(e) => { over = ''; dropMenu(e, e.dataTransfer!.getData('text/x-branch'), r.name) }}
    ondblclick={(e) => { e.stopPropagation(); void go(r) }} oncontextmenu={(e) => refMenu(e, r)}>
    {#if r.current}<Check size={12} strokeWidth={3} />{/if}
    <span class="cut">{r.label}</span>
    {#if r.kind === 'tag'}<TagIcon size={11} />{:else}{#if r.local}<Monitor size={11} />{/if}{#if r.remotes.length}<Cloud size={11} />{/if}{/if}
  </span>
{/snippet}

<div class="cols" aria-hidden="true">
  <span class="c-refs">{t('Dal / Tag', 'Branch / Tag')}</span>{#if !flat}<span style:width="{W}px">{t('Grafik', 'Graph')}</span>{/if}<span class="grow">{flat ? t(`${rows.length}${rows.length === 500 ? '+' : ''} sonuç`, `${rows.length}${rows.length === 500 ? '+' : ''} results`) : t('Commit mesajı', 'Commit message')}</span><span class="c-author">{t('Yazar', 'Author')}</span><span class="c-date">{t('Tarih', 'Date')}</span><span class="c-sha">SHA</span>
</div>
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div class="box" bind:this={box} bind:clientHeight={height} onscroll={scrolled} onkeydown={keys} tabindex="0" role="listbox" aria-label={t('Commit geçmişi', 'Commit history')}>
  <div class="all" style:height="{rows.length * H}px">
    {#if !flat}
      <svg width={W} height={(to - from) * H} style:top="{from * H}px" style:left="var(--refs)" aria-hidden="true">
        {#each app.graph.rows.slice(Math.max(0, from - 1), to) as r, k (k + Math.max(0, from - 1))}
          {@const y = (k + Math.max(0, from - 1) - from) * H + H / 2}
          {#each r.segments as s, n (n)}
            <path d={track(x(s.a), y, x(s.b), y + H, s.a === r.lane)} stroke="var(--l{s.color})" stroke-dasharray={s.dashed ? '3 4' : undefined} />
          {/each}
        {/each}
      </svg>
    {/if}
    {#each visible as c, k (c.sha)}
      {@const i = from + k}
      {@const g = flat ? undefined : app.graph.rows[i]}
      {@const list = refs.get(c.sha) ?? []}
      {@const color = g?.color ?? 0}
      <div class="row" class:sel={app.selected === c.sha || app.extra.includes(c.sha)} class:wip={c.sha === 'wip'} style:top="{i * H}px" style:--c="var(--l{color})" role="option" tabindex="-1" aria-selected={app.selected === c.sha}
        onclick={(e) => pick(c, e.metaKey || e.ctrlKey)} oncontextmenu={(e) => { if (c.sha === 'wip') return e.preventDefault(); if (!app.extra.includes(c.sha) && app.selected !== c.sha) void select(c.sha); commitMenu(e, c) }} onkeydown={() => {}}>
        <div class="c-refs refs">
          {#if list.length}
            {@render badge(list[0], color)}
            {#if list.length > 1}
              <span class="extra">+{list.length - 1}<span class="pop">{#each list.slice(1) as r (r.kind + r.name)}{@render badge(r, color)}{/each}</span></span>
            {/if}
            <i class="lead"></i>
          {/if}
        </div>
        {#if g}
          <div class="graph" style:width="{W}px">
            {#if list.length}<i class="lead to" style:width="{x(g.lane)}px"></i>{/if}
            <span class="node" style:left="{x(g.lane)}px" class:merge={c.parents.length > 1} class:stash={c.stash !== undefined}>
              {#if c.sha === 'wip'}{:else if c.stash !== undefined}<Archive size={11} />{:else if c.parents.length < 2}<Avatar name={c.author} email={c.email} size={20} />{/if}
            </span>
          </div>
        {/if}
        {#if c.sha === 'wip'}
          <span class="grow cut msg"><strong>{t('Commit edilmemiş değişiklikler', 'Uncommitted changes')}</strong></span>
          <span class="tally">
            {#if app.conflicts.length}<b class="minus">{t(`${app.conflicts.length} çakışma`, `${app.conflicts.length} conflicts`)}</b>{/if}
            {#if app.staged.length}<b class="plus">{t(`${app.staged.length} hazır`, `${app.staged.length} staged`)}</b>{/if}
            {#if app.unstaged.length}<b>{t(`${app.unstaged.length} bekliyor`, `${app.unstaged.length} unstaged`)}</b>{/if}
          </span>
        {:else}
          <span class="grow cut msg" class:quiet={c.parents.length > 1 || c.stash !== undefined}>{c.stash !== undefined ? stashName(stashOf(c) ?? { message: c.subject }) : c.subject}</span>
          <span class="c-author cut" title={c.email}>{c.author}</span>
          <span class="c-date" title={full(c.commitDate)}>{ago(c.commitDate)}</span>
          <span class="c-sha mono">{short(c.sha)}</span>
        {/if}
      </div>
    {/each}
  </div>
  {#if !rows.length}
    <div class="empty">
      {#if flat}<h2>{t('Eşleşen commit yok', 'No matching commits')}</h2><p>{t('Dosya adı için file:, kod parçası için code:, yazar için author: ile başla.', 'Start with file: for a file name, code: for a piece of code, or author: for a person.')}</p>
      {:else}<h2>{t('Henüz commit yok', 'No commits yet')}</h2><p>{t('Bu depoya bir dosya ekle, sonra sağ panelden ilk commit’ini at.', 'Add a file to this repository, then make the first commit from the panel on the right.')}</p>{/if}
    </div>
  {/if}
</div>

<style>
  .cols, .box { --refs: 176px; }
  .cols { display: flex; align-items: center; height: 26px; padding-right: 10px; border-bottom: 1px solid var(--line); color: var(--faint); font-size: 11.5px; flex: none; }
  .cols .c-refs { padding-left: 12px; }
  .cols .c-date, .cols .c-sha, .cols .c-author { color: inherit; }
  .cols .grow { padding-left: 8px; }
  .box { flex: 1; overflow: auto; position: relative; }
  .box:focus-visible { outline: none; }
  .all { position: relative; }
  svg { position: absolute; pointer-events: none; z-index: 1; overflow: hidden; }
  path { fill: none; stroke-width: 3; }
  .row { position: absolute; left: 0; right: 0; height: 32px; display: flex; align-items: center; padding-right: 10px; }
  .row:hover { background: color-mix(in srgb, var(--c) 7%, transparent); }
  .sel, .sel:hover { background: color-mix(in srgb, var(--c) 17%, transparent); }
  .sel::after { content: ''; position: absolute; right: 0; top: 0; bottom: 0; width: 3px; background: var(--c); }
  .c-refs { width: var(--refs); flex: none; }
  .refs { display: flex; align-items: center; gap: 3px; padding-left: 8px; height: 100%; }
  .badge { display: inline-flex; align-items: center; gap: 4px; height: 21px; max-width: 138px; padding: 0 7px; border-radius: 4px; background: color-mix(in srgb, var(--c) 26%, var(--bg2)); font-size: 12px; font-weight: 550; flex: 0 1 auto; min-width: 0; }
  .badge :global(svg) { flex: none; opacity: 0.8; }
  .badge.current { background: var(--signal); color: var(--on-signal); font-weight: 700; }
  .badge.tag { background: none; box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--c) 65%, var(--bg2)); border-radius: 11px 4px 4px 11px; }
  .badge.over { outline: 2px solid var(--signal); outline-offset: 1px; }
  .extra { position: relative; padding: 0 5px; border-radius: 4px; background: var(--bg4); font-size: 11px; line-height: 19px; flex: none; }
  .pop { display: none; position: absolute; left: 0; top: 100%; z-index: 5; flex-direction: column; align-items: flex-start; gap: 4px; padding: 6px; border-radius: 6px; background: var(--bg3); box-shadow: var(--shadow); }
  .pop .badge { max-width: 280px; }
  .extra:hover .pop { display: flex; }
  .row:has(.extra:hover) { z-index: 4; }
  .lead { flex: 1; min-width: 4px; height: 1px; background: color-mix(in srgb, var(--c) 60%, transparent); }
  .graph { position: relative; height: 100%; flex: none; }
  .lead.to { position: absolute; left: 0; top: 50%; }
  .node { position: absolute; top: 50%; z-index: 2; transform: translate(-50%, -50%); display: grid; place-items: center; width: 24px; height: 24px; border-radius: 50%; background: var(--bg2); border: 2px solid var(--c); }
  .node.merge { width: 13px; height: 13px; border-width: 3px; }
  .node.stash { width: 20px; height: 20px; border-radius: 4px; border-style: dashed; color: var(--mute); }
  .wip .node { width: 18px; height: 18px; border-style: dashed; }
  .msg { padding-left: 8px; }
  .quiet { color: var(--mute); }
  .c-author { width: 118px; flex: none; padding-left: 12px; color: var(--mute); }
  .c-date { width: 88px; flex: none; padding-left: 8px; color: var(--mute); white-space: nowrap; }
  .c-sha { width: 62px; flex: none; color: var(--faint); }
  .tally { display: flex; gap: 12px; color: var(--mute); flex: none; }
  .tally b { font-weight: 600; }
  .empty { position: absolute; inset: 0; }
  @container (max-width: 760px) { .c-sha { display: none; } .c-author { width: 90px; } .cols, .box { --refs: 140px; } }
  @container (max-width: 600px) { .c-author { display: none; } }
</style>
