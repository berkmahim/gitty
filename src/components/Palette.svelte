<script lang="ts">
  import { app, fetchAll, go, pull, push, rescan, reveal, switchWorkspace, t, undo, workspaceRepos } from '../lib/store.svelte'
  import { applyPatch, bulk, checkout, cloneRepo, createPull, initRepo, newBranch, newTag, openFolder, showWip, stash } from '../lib/actions'
  import { base } from '../lib/util'
  type Cmd = { name: string; type: string; run: () => unknown; hint?: string }
  let q = $state('')
  let at = $state(0)
  let el = $state<HTMLElement>()

  const all = $derived.by<Cmd[]>(() => {
    const s = app.snap
    const act = t('Komut', 'Command')
    return [
      ...workspaceRepos().map((p) => ({ name: base(p), type: t('Depo', 'Repository'), hint: app.sums[p]?.branch ?? '', run: () => go({ kind: 'repo', path: p }) })),
      ...app.cfg.workspaces.filter((w) => w.id !== app.cfg.active).map((w) => ({ name: w.name, type: 'Workspace', run: () => switchWorkspace(w.id) })),
      ...(s ? [
        { name: t('Değişiklikleri göster', 'Show changes'), type: act, run: showWip }, { name: 'Pull', type: act, run: () => pull() }, { name: 'Push', type: act, run: () => push() }, { name: 'Fetch', type: act, run: () => fetchAll() },
        { name: t('Yeni dal…', 'New branch…'), type: act, run: () => newBranch() }, { name: t('Yeni tag…', 'New tag…'), type: act, run: () => newTag() }, { name: t('Stash’e al…', 'Stash changes…'), type: act, run: () => stash() },
        { name: t('Pull request aç…', 'Open pull request…'), type: act, run: () => createPull() }, { name: t('Patch uygula…', 'Apply patch…'), type: act, run: applyPatch }, { name: t('Geri al', 'Undo'), type: act, run: () => undo('back') },
        { name: t('Depo ayarları', 'Repository settings'), type: act, run: () => (app.settings = 'repo') },
      ] : []),
      { name: t('Depo veya klasör ekle…', 'Add repository or folder…'), type: act, run: openFolder }, { name: t('Klonla…', 'Clone…'), type: act, run: () => cloneRepo() }, { name: t('Yeni depo oluştur…', 'Create repository…'), type: act, run: initRepo },
      { name: t('Workspace’teki her depoyu fetch et', 'Fetch every repository in this workspace'), type: act, run: () => bulk('fetch', workspaceRepos()) }, { name: t('Workspace’teki her depoyu pull et', 'Pull every repository in this workspace'), type: act, run: () => bulk('pull', workspaceRepos()) },
      { name: t('Klasörleri yeniden tara', 'Rescan folders'), type: act, run: rescan }, { name: t('Workspace ayarları', 'Workspace settings'), type: act, run: () => (app.settings = 'workspace') }, { name: t('Ayarlar', 'Settings'), type: act, run: () => (app.settings = 'app') }, { name: t('Git komut kaydı', 'Git command log'), type: act, run: () => (app.activity = true) },
      ...(s?.branches ?? []).filter((b) => !b.current).map((b) => ({ name: b.name, type: t('Dala geç', 'Switch to'), run: () => checkout(b.name, 'branch') })),
      ...(s?.remoteBranches ?? []).map((b) => ({ name: `${b.remote}/${b.name}`, type: t('Uzak dal', 'Remote branch'), run: () => reveal(b.sha) })),
      ...(s?.tags ?? []).map((g) => ({ name: g.name, type: 'Tag', run: () => reveal(g.sha) })),
    ]
  })
  /** Letters in order, with a preference for prefixes and tight matches. */
  function score(name: string, q: string): number {
    const n = name.toLocaleLowerCase()
    const i = n.indexOf(q)
    if (i >= 0) return i === 0 ? 0 : /[\s/_-]/.test(n[i - 1]) ? 1 : 2
    let k = 0
    for (const c of n) if (c === q[k]) k++
    return k === q.length ? 5 : -1
  }
  const list = $derived.by(() => {
    const x = q.trim().toLocaleLowerCase()
    if (!x) return all.slice(0, 60)
    return all.map((c) => ({ c, s: score(c.name, x) })).filter((r) => r.s >= 0).sort((a, b) => a.s - b.s || a.c.name.length - b.c.name.length).slice(0, 60).map((r) => r.c)
  })
  $effect(() => { void q; at = 0 })
  $effect(() => { el?.children[at]?.scrollIntoView({ block: 'nearest' }) })
  function run(c?: Cmd) {
    if (!c) return
    app.palette = false
    void c.run()
  }
  function key(e: KeyboardEvent) {
    if (e.key === 'ArrowDown') at = Math.min(list.length - 1, at + 1)
    else if (e.key === 'ArrowUp') at = Math.max(0, at - 1)
    else if (e.key === 'Enter') run(list[at])
    else if (e.key === 'Escape') app.palette = false
    else return
    e.preventDefault()
    e.stopPropagation()
  }
  const focus = (n: HTMLElement) => n.focus()
</script>

<div class="veil" role="presentation" onpointerdown={(e) => e.target === e.currentTarget && (app.palette = false)}>
  <div class="box" role="dialog" aria-label={t('Komutlar', 'Commands')}>
    <input use:focus bind:value={q} onkeydown={key} placeholder={t('Depo, dal, tag veya komut', 'Repository, branch, tag or command')} />
    <div class="list" bind:this={el}>
      {#each list as c, i (i)}<button class:on={i === at} tabindex="-1" onpointermove={() => (at = i)} onclick={() => run(c)}><span class="cut grow">{c.name}</span>{#if c.hint}<small class="mute cut">{c.hint}</small>{/if}<small>{c.type}</small></button>
      {:else}<p>{t('Eşleşme yok.', 'No matches.')}</p>{/each}
    </div>
  </div>
</div>

<style>
  .veil { position: fixed; inset: 0; z-index: 55; background: #0006; }
  .box { width: 560px; max-width: calc(100vw - 40px); margin: 11vh auto 0; border-radius: 10px; overflow: hidden; background: var(--bg2); border: 1px solid var(--line); box-shadow: var(--shadow); }
  input { width: 100%; height: 48px; padding: 0 18px; border: 0; border-bottom: 1px solid var(--line); background: none; font-size: 15px; outline: none; }
  .list { max-height: 50vh; overflow-y: auto; padding: 6px; }
  button { display: flex; align-items: center; gap: 12px; width: 100%; height: 32px; padding: 0 12px; border-radius: 6px; }
  .on { background: var(--bg4); }
  small { color: var(--faint); flex: none; max-width: 180px; }
  p { padding: 14px; color: var(--faint); }
</style>
