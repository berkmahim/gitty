<script lang="ts">
  import { rebasing, run, t } from '../lib/store.svelte'
  import { short } from '../lib/util'
  import Modal from './Modal.svelte'
  import Avatar from './Avatar.svelte'
  import { ChevronDown, ChevronUp } from '@lucide/svelte'
  import type { Commit } from '../lib/types'

  type Row = { c: Commit; action: string; message: string }
  /** Newest first, as in the graph; Git receives it reversed. */
  let rows = $state<Row[]>(rebasing.now!.commits.map((c) => ({ c, action: 'pick', message: c.subject })))
  const base = rebasing.now!.base
  const kept = $derived(rows.filter((r) => r.action !== 'drop'))
  const bad = $derived(!kept.length || ['squash', 'fixup'].includes(kept[kept.length - 1].action))
  const actions = $derived([['pick', t('Olduğu gibi al', 'Keep')], ['reword', t('Mesajı değiştir', 'Reword')], ['squash', t('Alttakiyle birleştir', 'Squash into below')], ['fixup', t('Birleştir, mesajı at', 'Fixup into below')], ['drop', t('Sil', 'Drop')]])
  function move(i: number, d: number) {
    const [r] = rows.splice(i, 1)
    rows.splice(i + d, 0, r)
  }
  let from = -1
  const close = () => (rebasing.now = null)
  async function start() {
    const todo = [...$state.snapshot(rows)].reverse().map((r) => ({ sha: r.c.sha, action: r.action, message: r.action === 'reword' || (r.action === 'squash' && r.message !== r.c.subject) ? r.message : null }))
    close()
    await run({ do: 'rebase-interactive', base, todo }, { label: t('Etkileşimli rebase', 'Interactive rebase'), done: t('Commit’ler düzenlendi', 'Commits rewritten') })
  }
</script>

<Modal title={t('Commit’leri düzenle', 'Rewrite commits')} {close} width={760}>
  <p class="mute">{t('En yeni üstte. Sürükleyerek veya oklarla sırala. Daha önce push edilmiş commit’leri değiştirirsen zorla push gerekir.', 'Newest on top. Drag or use the arrows to reorder. Rewriting commits you already pushed needs a force push.')}</p>
  <div class="rows" role="list">
    {#each rows as r, i (r.c.sha)}
      <div class="row {r.action}" role="listitem" draggable="true" ondragstart={() => (from = i)} ondragover={(e) => { e.preventDefault(); if (from >= 0 && from !== i) { const [x] = rows.splice(from, 1); rows.splice(i, 0, x); from = i } }} ondragend={() => (from = -1)}>
        <span class="move"><button class="icon" aria-label={t('Yukarı', 'Up')} disabled={i === 0} onclick={() => move(i, -1)}><ChevronUp size={13} /></button><button class="icon" aria-label={t('Aşağı', 'Down')} disabled={i === rows.length - 1} onclick={() => move(i, 1)}><ChevronDown size={13} /></button></span>
        <select class="input" bind:value={r.action} aria-label={t('İşlem', 'Action')}>{#each actions as [v, n] (v)}<option value={v}>{n}</option>{/each}</select>
        <Avatar name={r.c.author} email={r.c.email} size={20} />
        {#if r.action === 'reword' || r.action === 'squash'}<textarea class="input" rows="1" bind:value={r.message} aria-label={t('Mesaj', 'Message')}></textarea>{:else}<span class="cut grow">{r.c.subject}</span>{/if}
        <span class="mono faint">{short(r.c.sha)}</span>
      </div>
    {/each}
  </div>
  {#if bad}<p class="minus">{t('En alttaki commit’in birleşeceği bir commit yok. “Olduğu gibi al” seç.', 'The bottom commit has nothing below it to join. Set it to Keep.')}</p>{/if}
  {#snippet footer()}<button class="btn" onclick={close}>{t('Vazgeç', 'Cancel')}</button><button class="btn primary" disabled={bad} onclick={start}>{t('Rebase’i başlat', 'Start rebase')}</button>{/snippet}
</Modal>

<style>
  .rows { margin: 12px 0; }
  .row { display: flex; align-items: center; gap: 9px; min-height: 40px; padding: 4px 8px; border-bottom: 1px solid var(--line); }
  .row:hover { background: var(--bg3); }
  .move { display: flex; flex-direction: column; }
  .move .icon { width: 20px; height: 15px; }
  select { width: 170px; height: 28px; flex: none; }
  textarea { flex: 1; min-height: 28px; padding: 3px 8px; }
  .drop .cut { text-decoration: line-through; color: var(--faint); }
  .squash, .fixup { padding-left: 26px; }
</style>
