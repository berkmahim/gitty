<script lang="ts">
  import { api } from '../lib/api'
  import { app, ask, run, t } from '../lib/store.svelte'
  import { parse, type Part } from '../lib/conflict'
  import { base, dirOf } from '../lib/util'
  import { X } from '@lucide/svelte'
  let { file }: { file: string } = $props()

  let info = $state<{ hasOurs: boolean; hasTheirs: boolean; binary: boolean } | null>(null)
  let parts = $state<Part[]>([])
  /** Chosen text per conflict; undefined while undecided. */
  let picks = $state<Record<number, string>>({})
  let raw = $state<string | null>(null)
  $effect(() => {
    api<{ content: string; hasOurs: boolean; hasTheirs: boolean; binary: boolean }>('conflict', { path: app.snap!.path, file }).then((c) => {
      info = c
      parts = parse(c.content)
      picks = {}
    })
  })
  const clashes = $derived(parts.flatMap((p, i) => (p.kind === 'clash' ? [i] : [])))
  const left = $derived(clashes.filter((i) => picks[i] === undefined).length)
  const result = $derived(
    parts.flatMap((p, i) => (p.kind === 'text' ? p.lines : picks[i] === undefined ? [`<<<<<<< ${p.a}`, ...p.ours, '=======', ...p.theirs, `>>>>>>> ${p.b}`] : picks[i] === '' ? [] : picks[i].split('\n'))).join('\n'),
  )
  const rebase = $derived(app.snap?.operation?.kind === 'rebase')
  const oursName = $derived(rebase ? t('Hedef dal', 'Target branch') : t('Senin dalın', 'Your branch'))
  const theirsName = $derived(rebase ? t('Taşınan commit', 'Commit being moved') : t('Gelen', 'Incoming'))

  async function take(side: 'ours' | 'theirs') {
    await run({ do: 'resolve', path: file, side }, { label: t('Çözülüyor', 'Resolving'), undo: false })
  }
  async function finish() {
    const content = raw ?? result
    if (/^(<{7}|>{7})( |\r?$)/m.test(content)) {
      const v = await ask({ title: t('Dosyada hâlâ çakışma işareti var', 'The file still has conflict markers'), body: t('Bu haliyle kaydedersen işaretler commit’e girer.', 'If you save now, the markers end up in the commit.'), confirm: t('Yine de kaydet', 'Save anyway'), danger: true })
      if (!v) return
    }
    await run({ do: 'resolve', path: file, content }, { label: t('Çözülüyor', 'Resolving'), done: t(`${base(file)} çözüldü`, `Resolved ${base(file)}`), undo: false })
  }
</script>

<header>
  <span class="cut"><strong>{base(file)}</strong> <span class="faint">{dirOf(file)}</span></span>
  <span class="grow"></span>
  {#if clashes.length}<span class="mute">{left ? t(`${left} çakışma kaldı`, `${left} left`) : t('Hepsi seçildi', 'All chosen')}</span>{/if}
  <button class="btn small" onclick={() => take('ours')}>{info && !info.hasOurs ? t(`${oursName}: silinsin`, `${oursName}: delete`) : t(`Tümü: ${oursName}`, `All: ${oursName}`)}</button>
  <button class="btn small" onclick={() => take('theirs')}>{info && !info.hasTheirs ? t(`${theirsName}: silinsin`, `${theirsName}: delete`) : t(`Tümü: ${theirsName}`, `All: ${theirsName}`)}</button>
  {#if info && !info.binary}
    <button class="btn small" onclick={() => (raw = raw === null ? result : null)}>{raw === null ? t('Elle düzenle', 'Edit by hand') : t('Seçimlere dön', 'Back to choices')}</button>
    <button class="btn small primary" disabled={raw === null && left > 0} onclick={finish}>{t('Çözüldü, kaydet', 'Save as resolved')}</button>
  {/if}
  <button class="icon" title={t('Kapat', 'Close')} onclick={() => (app.center = null)}><X size={16} /></button>
</header>

{#if info?.binary}
  <div class="empty"><p>{t('İkili dosya birleştirilemez. Yukarıdan bir tarafı seç.', 'A binary file cannot be merged. Choose a side above.')}</p></div>
{:else if raw !== null}
  <textarea class="edit" bind:value={raw} spellcheck="false" aria-label={t('Dosya içeriği', 'File content')}></textarea>
{:else}
  <div class="scroll">
    {#if info && !clashes.length}<p class="note">{!info.hasOurs || !info.hasTheirs ? t('Bir taraf dosyayı silmiş, diğeri değiştirmiş. Yukarıdan birini seç ya da bu haliyle kaydet.', 'One side deleted this file and the other changed it. Choose a side above, or save it as it is.') : t('Dosyada çakışma işareti kalmamış. Kaydedebilirsin.', 'No conflict markers are left. You can save it.')}</p>{/if}
    {#each parts as p, i (i)}
      {#if p.kind === 'text'}
        <pre>{p.lines.length > 14 ? [...p.lines.slice(0, 6), `⋯ ${p.lines.length - 12} ${t('satır', 'lines')}`, ...p.lines.slice(-6)].join('\n') : p.lines.join('\n')}</pre>
      {:else}
        {@const ours = p.ours.join('\n')}
        {@const theirs = p.theirs.join('\n')}
        <div class="clash" class:done={picks[i] !== undefined}>
          <div class="sides">
            <button class:on={picks[i] === ours} onclick={() => (picks[i] = ours)}><span>{oursName} <small class="faint">{p.a}</small></span><pre>{ours || t('(boş)', '(empty)')}</pre></button>
            <button class:on={picks[i] === theirs} onclick={() => (picks[i] = theirs)}><span>{theirsName} <small class="faint">{p.b}</small></span><pre>{theirs || t('(boş)', '(empty)')}</pre></button>
          </div>
          <div class="both">
            <button class="btn small" onclick={() => (picks[i] = [...p.ours, ...p.theirs].join('\n'))}>{t('İkisini de al', 'Keep both')}</button>
            <button class="btn small" onclick={() => (picks[i] = [...p.theirs, ...p.ours].join('\n'))}>{t('İkisi, ters sırada', 'Both, reversed')}</button>
            {#if picks[i] !== undefined}<button class="btn small" onclick={() => delete picks[i]}>{t('Seçimi kaldır', 'Clear choice')}</button>{/if}
          </div>
          {#if picks[i] !== undefined}<label>{t('Sonuç', 'Result')}<textarea class="input mono" rows={Math.min(12, picks[i].split('\n').length + 1)} bind:value={picks[i]} spellcheck="false"></textarea></label>{/if}
        </div>
      {/if}
    {/each}
  </div>
{/if}

<style>
  header { display: flex; align-items: center; gap: 6px; min-height: 40px; padding: 5px 8px 5px 14px; border-bottom: 1px solid var(--line); flex: none; flex-wrap: wrap; }
  .scroll { flex: 1; overflow: auto; padding: 10px 14px 24px; }
  pre { margin: 0; font: 400 12.5px/20px var(--mono); color: var(--mute); white-space: pre-wrap; overflow-wrap: anywhere; -webkit-user-select: text; user-select: text; }
  .note { padding: 8px 12px; margin-bottom: 10px; border-radius: 6px; background: var(--bg3); }
  .clash { margin: 10px 0; padding: 10px; border-radius: 8px; background: color-mix(in srgb, var(--l6) 14%, var(--bg2)); }
  .clash.done { background: color-mix(in srgb, var(--add) 12%, var(--bg2)); }
  .sides { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }
  .sides button { padding: 8px 10px; border-radius: 6px; background: var(--bg2); border: 2px solid transparent; vertical-align: top; }
  .sides button > span { display: block; margin-bottom: 4px; font-weight: 600; }
  .sides button:hover { border-color: var(--bg4); }
  .sides button.on { border-color: var(--signal); }
  .sides pre { color: var(--text); }
  .both { display: flex; gap: 6px; margin-top: 8px; }
  label { display: block; margin-top: 8px; color: var(--mute); }
  label textarea { margin-top: 4px; color: var(--text); }
  .edit { flex: 1; padding: 12px 14px; border: 0; background: var(--bg2); font: 400 12.5px/20px var(--mono); resize: none; -webkit-user-select: text; user-select: text; }
</style>
