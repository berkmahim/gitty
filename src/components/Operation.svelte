<script lang="ts">
  import { app, run, t } from '../lib/store.svelte'
  import { bisectStep } from '../lib/actions'
  const o = $derived(app.snap?.operation)
  const names: Record<string, string> = { merge: 'Merge', rebase: 'Rebase', 'cherry-pick': 'Cherry-pick', revert: 'Revert', am: 'Patch', bisect: 'Bisect' }
  async function go(what: string, label: string) {
    const path = app.snap!.path
    const d = app.drafts[path]
    // The merge message may have been edited in the commit box.
    const message = d?.subject.trim() ? d.subject.trim() + (d.body.trim() ? '\n\n' + d.body.trim() : '') : ''
    const r = await run(what === 'continue' && o?.kind === 'merge' && message ? { do: 'commit', message } : { do: what }, { label, undo: false })
    if (r) delete app.drafts[path]
  }
</script>

{#if o}
  <div class="op" role="status">
    <strong>{names[o.kind] ?? o.kind}{#if o.branch}: {o.branch}{/if}</strong>
    <span class="grow">
      {#if o.kind === 'bisect'}{t('Bu commit’i dene: hata burada var mı?', 'Test this commit: is the bug here?')}
      {:else if app.conflicts.length}{t(`${app.conflicts.length} dosyada çakışma var. Çözüp devam et.`, `${app.conflicts.length} files have conflicts. Resolve them to continue.`)}
      {:else}{t('Çakışma kalmadı, devam edebilirsin.', 'No conflicts left, ready to continue.')}{/if}
      {#if o.total}<span class="faint">{o.step}/{o.total}</span>{/if}
    </span>
    {#if o.kind === 'bisect'}
      <button class="btn small" onclick={() => bisectStep('good')}>{t('Sorunsuz', 'Good')}</button>
      <button class="btn small" onclick={() => bisectStep('bad')}>{t('Hatalı', 'Bad')}</button>
      <button class="btn small" onclick={() => bisectStep('skip')}>{t('Atla', 'Skip')}</button>
      <button class="btn small" onclick={() => bisectStep('reset')}>{t('Aramayı bitir', 'End search')}</button>
    {:else}
      {#if o.kind !== 'merge'}<button class="btn small" onclick={() => go('skip', t('Atlanıyor', 'Skipping'))}>{t('Bu commit’i atla', 'Skip this commit')}</button>{/if}
      <button class="btn small" onclick={() => go('abort', t('İptal ediliyor', 'Aborting'))}>{t('İptal et', 'Abort')}</button>
      <button class="btn small primary" disabled={app.conflicts.length > 0} onclick={() => go('continue', t('Devam ediliyor', 'Continuing'))}>{t('Devam et', 'Continue')}</button>
    {/if}
  </div>
{/if}

<style>
  .op { display: flex; align-items: center; gap: 10px; padding: 8px 12px; background: color-mix(in srgb, var(--l6) 20%, var(--bg2)); flex: none; }
</style>
