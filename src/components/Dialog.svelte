<script lang="ts">
  import { dialog, t, type Values } from '../lib/store.svelte'
  import { pickFolder } from '../lib/api'
  import Modal from './Modal.svelte'
  const d = dialog.now!
  let v = $state<Values>(Object.fromEntries((d.fields ?? []).map((f) => [f.key, f.value ?? (f.type === 'check' ? false : '')])))
  const fields = $derived((d.fields ?? []).filter((f) => !f.when || f.when(v)))
  const ok = $derived(fields.every((f) => f.optional || f.type === 'check' || String(v[f.key] ?? '').trim()))
  function submit(alt?: string) {
    if (ok) d.done(alt ? { ...$state.snapshot(v), alt } : $state.snapshot(v))
  }
</script>

<Modal title={d.title} close={() => d.done(null)}>
  <form id="ask" onsubmit={(e) => { e.preventDefault(); submit() }}>
    {#if d.body}<p class="mute sel">{d.body}</p>{/if}
    {#each fields as f (f.key)}
      {#if f.type === 'check'}
        <label class="check"><input type="checkbox" bind:checked={v[f.key]} />{f.label}</label>
      {:else}
        <label>{f.label}
          {#if f.type === 'area'}<textarea class="input" rows="5" bind:value={v[f.key]} placeholder={f.placeholder} onkeydown={(e) => { if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) submit() }}></textarea>
          {:else if f.type === 'select'}<select class="input" bind:value={v[f.key]}>{#each f.options! as o (o.value)}<option value={o.value}>{o.label}</option>{/each}</select>
          {:else if f.type === 'folder'}<span class="pick"><input class="input" bind:value={v[f.key]} /><button type="button" class="btn" onclick={async () => { const p = await pickFolder(f.label); if (p) v[f.key] = p }}>{t('Seç', 'Choose')}</button></span>
          {:else}<input class="input" bind:value={v[f.key]} placeholder={f.placeholder} autocapitalize="off" autocomplete="off" spellcheck="false" />{/if}
          {#if f.hint}<small class="faint">{f.hint}</small>{/if}
        </label>
      {/if}
    {/each}
  </form>
  {#snippet footer()}
    <button class="btn" onclick={() => d.done(null)}>{t('Vazgeç', 'Cancel')}</button>
    {#if d.alt}<button class="btn" onclick={() => submit(d.alt!.value)}>{d.alt.label}</button>{/if}
    <button form="ask" class="btn {d.danger ? 'danger' : 'primary'}" disabled={!ok}>{d.confirm}</button>
  {/snippet}
</Modal>

<style>
  form { display: flex; flex-direction: column; gap: 14px; }
  p { white-space: pre-wrap; overflow-wrap: anywhere; }
  label { display: flex; flex-direction: column; gap: 5px; color: var(--mute); }
  label .input { color: var(--text); }
  .check { flex-direction: row; align-items: center; gap: 8px; color: var(--text); }
  .pick { display: flex; gap: 6px; }
</style>
