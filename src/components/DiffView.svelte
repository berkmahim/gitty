<script lang="ts">
  import { api } from '../lib/api'
  import { app, fail, refresh, save, t } from '../lib/store.svelte'
  import { fileViews, stage, unstage } from '../lib/actions'
  import { openMenu, type Center } from '../lib/store.svelte'
  import { base, dirOf } from '../lib/util'
  import { languageOf, mark, paint, wordRange } from '../lib/highlight'
  import { ChevronDown, ChevronUp, Columns2, Ellipsis, Pilcrow, Rows2, UnfoldVertical, X } from '@lucide/svelte'
  import type { FileDiff, Line } from '../lib/types'

  type C = Extract<Center, { kind: 'diff' }>
  const c = $derived(app.center as C)
  const s = $derived(app.cfg.settings)
  const kind = $derived(c.source.kind)
  const live = $derived(kind === 'unstaged' || kind === 'staged' || kind === 'untracked')
  let whole = $state(false)
  let d = $state.raw<FileDiff | null>(null)
  let error = $state('')
  let picked = $state<Set<string>>(new Set())
  let scroller = $state<HTMLElement>()

  let shown = ''
  $effect(() => {
    const { source, file, old } = c
    const args = { path: app.snap!.path, source: $state.snapshot(source), file, old, context: whole ? 1_000_000 : 3, ignoreWs: s.ignoreWs }
    if (live) void app.snap!.signature
    const id = JSON.stringify([source, file])
    let on = true
    api<FileDiff>('diff', args).then(
      (r) => {
        if (!on) return
        d = r
        error = ''
        picked = new Set()
        if (id !== shown) scroller?.scrollTo(0, 0)
        shown = id
      },
      (e) => on && (error = e.message),
    )
    return () => (on = false)
  })

  const at = $derived(c.list.findIndex((x) => x.path === c.file && x.source.kind === kind))
  function step(n: number) {
    const x = c.list[at + n]
    if (x) app.center = { ...c, file: x.path, old: x.old, source: x.source }
  }

  const lang = $derived(languageOf(c.file))
  type Cell = { l: Line; h: number; i: number; html: string } | null
  /** Highlighted lines with changed words marked, paired for the side-by-side view. */
  const hunks = $derived.by(() =>
    (d?.hunks ?? []).map((h, hi) => {
      const cells = h.lines.map((l, i) => ({ l, h: hi, i, html: paint(l.text, lang) }))
      const pairs: [Cell, Cell][] = []
      for (let i = 0; i < cells.length; ) {
        if (cells[i].l.t === ' ') {
          pairs.push([cells[i], cells[i]])
          i++
          continue
        }
        const del = []
        const add = []
        while (cells[i]?.l.t === '-') del.push(cells[i++])
        while (cells[i]?.l.t === '+') add.push(cells[i++])
        for (let k = 0; k < Math.max(del.length, add.length); k++) {
          const [a, b] = [del[k] ?? null, add[k] ?? null]
          if (a && b && a.l.text.length < 400 && b.l.text.length < 400) {
            const w = wordRange(a.l.text, b.l.text)
            if (w) {
              a.html = mark(a.html, w[0], w[1])
              b.html = mark(b.html, w[0], w[2])
            }
          }
          pairs.push([a, b])
        }
      }
      return { header: h.header, cells, pairs }
    }),
  )
  const can = $derived(live && !!d && !d.partial && !d.binary && !s.ignoreWs)
  const key = (x: Cell) => `${x!.h}:${x!.i}`

  // Dragging over line numbers selects a run of changed lines.
  let dragging: boolean | null = null
  function grab(x: Cell) {
    if (!can || !x || x.l.t === ' ') return
    dragging = !picked.has(key(x))
    touch(x)
  }
  function touch(x: Cell) {
    if (dragging === null || !x || x.l.t === ' ') return
    const n = new Set(picked)
    if (dragging) n.add(key(x))
    else n.delete(key(x))
    picked = n
  }
  async function apply(mode: 'stage' | 'unstage' | 'discard', lines: [number, number][]) {
    try {
      await api('apply_lines', { path: app.snap!.path, diff: d, picked: lines, mode })
    } catch (e) {
      fail(e)
    }
    await refresh()
  }
  const ofHunk = (h: number) => d!.hunks[h].lines.flatMap((l, i) => (l.t === ' ' ? [] : [[h, i] as [number, number]]))
  const chosen = () => [...picked].map((k) => k.split(':').map(Number) as [number, number])
  const title = $derived(kind === 'staged' ? t('Commit’e hazır', 'Staged') : kind === 'unstaged' ? t('Bekliyor', 'Unstaged') : kind === 'untracked' ? t('Yeni dosya', 'New file') : '')
</script>

<svelte:window onpointerup={() => (dragging = null)} />

{#snippet acts(lines: () => [number, number][], word: string)}
  {#if kind === 'staged'}<button class="btn small" onclick={() => apply('unstage', lines())}>{t(`${word} hazırdan çıkar`, `Unstage ${word}`)}</button>
  {:else}
    {#if kind === 'unstaged'}<button class="btn small" onclick={() => apply('discard', lines())}>{t(`${word} at`, `Discard ${word}`)}</button>{/if}
    <button class="btn small" onclick={() => apply('stage', lines())}>{t(`${word} hazırla`, `Stage ${word}`)}</button>
  {/if}
{/snippet}
{#snippet num(x: Cell, side: 'old' | 'new')}
  <span class="n {x && x.l.t !== ' ' ? (x.l.t === '+' ? 'add' : 'del') : ''}" class:can={can && x && x.l.t !== ' '} class:on={x && picked.has(key(x))} role="presentation" onpointerdown={() => grab(x)} onpointerenter={() => touch(x)}>{x?.l[side] ?? ''}</span>
{/snippet}

<header>
  <span class="cut file" title={c.file}><strong>{base(c.file)}</strong> <span class="faint">{dirOf(c.file)}</span></span>
  {#if title}<span class="tag">{title}</span>{/if}
  <span class="grow"></span>
  {#if kind === 'unstaged' || kind === 'untracked'}<button class="btn small" onclick={() => stage([c.file])}>{t('Dosyayı hazırla', 'Stage file')}</button>{/if}
  {#if kind === 'staged'}<button class="btn small" onclick={() => unstage([c.file])}>{t('Dosyayı çıkar', 'Unstage file')}</button>{/if}
  {#if c.list.length > 1}
    <span class="faint pos">{at + 1}/{c.list.length}</span>
    <button class="icon" title={t('Önceki dosya', 'Previous file')} disabled={at <= 0} onclick={() => step(-1)}><ChevronUp size={16} /></button>
    <button class="icon" title={t('Sonraki dosya', 'Next file')} disabled={at >= c.list.length - 1} onclick={() => step(1)}><ChevronDown size={16} /></button>
  {/if}
  <button class="icon" class:on={whole} title={t('Dosyanın tamamını göster', 'Show whole file')} onclick={() => (whole = !whole)}><UnfoldVertical size={15} /></button>
  <button class="icon" class:on={s.ignoreWs} title={t('Boşluk değişikliklerini gizle', 'Hide whitespace changes')} onclick={() => { s.ignoreWs = !s.ignoreWs; save() }}><Pilcrow size={15} /></button>
  <button class="icon" title={s.split ? t('Tek sütun', 'Unified') : t('Yan yana', 'Side by side')} onclick={() => { s.split = !s.split; save() }}>{#if s.split}<Rows2 size={15} />{:else}<Columns2 size={15} />{/if}</button>
  <button class="icon" aria-label={t('Dosya işlemleri', 'File actions')} onclick={(e) => openMenu(e, fileViews(c.file, c.source.kind === 'commit' ? c.source.sha : null, kind === 'untracked'))}><Ellipsis size={15} /></button>
  <button class="icon" title={t('Kapat (Esc)', 'Close (Esc)')} onclick={() => (app.center = null)}><X size={16} /></button>
</header>

<div class="diff" bind:this={scroller}>
  {#if error}<div class="empty"><p class="sel">{error}</p></div>
  {:else if d}
    {#if d.oldImage || d.newImage}
      <div class="images">
        {#if d.oldImage}<figure><img src={d.oldImage} alt={t('Eski hali', 'Before')} /><figcaption class="minus">{t('Eski hali', 'Before')}</figcaption></figure>{/if}
        {#if d.newImage}<figure><img src={d.newImage} alt={t('Yeni hali', 'After')} /><figcaption class="plus">{t('Yeni hali', 'After')}</figcaption></figure>{/if}
      </div>
    {:else if d.binary}<div class="empty"><p>{t('İkili dosya, içeriği gösterilemiyor.', 'Binary file, contents not shown.')}</p></div>
    {:else if !d.hunks.length}<div class="empty"><p>{d.mode && !d.added && !d.deleted ? t(`Yalnızca dosya izni değişti: ${d.mode}`, `Only the file mode changed: ${d.mode}`) : c.old && c.old !== c.file ? t(`İçerik aynı, dosya taşındı: ${c.old}`, `Moved from ${c.old} without changes`) : t('Gösterilecek satır değişikliği yok.', 'No line changes to show.')}</p></div>{/if}
    {#if d.partial}<p class="note">{t('Bu dosya çok büyük ya da UTF-8 değil. Satır satır hazırlama kapalı, dosyanın tamamını hazırlayabilirsin.', 'This file is very large or not UTF-8. Line staging is off, but you can stage the whole file.')}</p>{/if}
    {#each hunks as h, hi (hi)}
      <div class="hunk">
        <div class="hh"><span class="mono cut">{h.header.replace(/^@@ (.*?) @@ ?/, (_, r) => r + '   ')}</span><span class="grow"></span>{#if can}<span class="acts">{@render acts(() => ofHunk(hi), t('Bölümü', 'hunk'))}</span>{/if}</div>
        {#if s.split}
          <div class="split">
            {#each h.pairs as [a, b], i (i)}
              {@render num(a, 'old')}<code class={a ? (a.l.t === '-' ? 'del' : '') : 'gap'}>{#if a}{@html a.html}{/if}</code>
              {@render num(b, 'new')}<code class={b ? (b.l.t === '+' ? 'add' : '') : 'gap'}>{#if b}{@html b.html}{/if}</code>
            {/each}
          </div>
        {:else}
          <div class="uni">
            {#each h.cells as x (x.i)}
              {@render num(x, 'old')}{@render num(x, 'new')}<code class={x.l.t === '+' ? 'add' : x.l.t === '-' ? 'del' : ''}><b>{x.l.t}</b>{@html x.html}{#if x.l.noEol}<em title={t('Dosya sonunda satır sonu yok', 'No newline at end of file')}>⏎</em>{/if}</code>
            {/each}
          </div>
        {/if}
      </div>
    {/each}
  {/if}
</div>
{#if picked.size}
  <div class="bar"><span class="grow">{t(`${picked.size} satır seçili`, `${picked.size} lines selected`)}</span>{@render acts(chosen, t('Satırları', 'lines'))}<button class="btn small" onclick={() => (picked = new Set())}>{t('Seçimi bırak', 'Clear')}</button></div>
{/if}

<style>
  header { display: flex; align-items: center; gap: 4px; height: 40px; padding: 0 8px 0 14px; border-bottom: 1px solid var(--line); flex: none; }
  .file { flex: 0 1 auto; }
  .tag { margin-left: 6px; padding: 0 7px; border-radius: 4px; background: var(--bg3); color: var(--mute); font-size: 11.5px; line-height: 19px; flex: none; }
  .pos { margin-left: 6px; font-variant-numeric: tabular-nums; }
  .diff { flex: 1; overflow: auto; padding-bottom: 20px; }
  .note { margin: 10px 14px; padding: 8px 12px; border-radius: 6px; background: var(--bg3); }
  .hunk { content-visibility: auto; contain-intrinsic-size: auto 300px; min-width: max-content; }
  .hh { position: sticky; left: 0; display: flex; align-items: center; gap: 8px; height: 30px; max-width: 100cqw; padding: 0 10px 0 14px; background: var(--bg1); color: var(--faint); }
  .acts { display: flex; gap: 5px; flex: none; }
  .uni, .split { display: grid; font: 400 12.5px/20px var(--mono); tab-size: 4; }
  .uni { grid-template-columns: 46px 46px 1fr; }
  .split { grid-template-columns: 46px calc(50cqw - 46px) 46px calc(50cqw - 46px); }
  .n { padding-right: 8px; text-align: right; color: var(--faint); font-size: 11px; background: var(--bg2); }
  .can { cursor: pointer; }
  .can:hover { color: var(--text); box-shadow: inset 3px 0 var(--signal); }
  .n.add { background: var(--add-bg); }
  .n.del { background: var(--del-bg); }
  .n.on { background: var(--signal); color: var(--on-signal); }
  code { font: inherit; white-space: pre; padding: 0 10px; -webkit-user-select: text; user-select: text; min-width: 0; min-height: 20px; }
  .split code { white-space: pre-wrap; overflow-wrap: anywhere; }
  code b { display: inline-block; width: 14px; margin-left: -4px; font-weight: 400; color: var(--faint); -webkit-user-select: none; user-select: none; }
  code.add { background: var(--add-bg); }
  code.del { background: var(--del-bg); }
  code.gap { background: var(--bg1); }
  code em { color: var(--faint); font-style: normal; margin-left: 4px; }
  .add :global(mark) { background: var(--add-word); color: inherit; border-radius: 2px; }
  .del :global(mark) { background: var(--del-word); color: inherit; border-radius: 2px; }
  .bar { display: flex; align-items: center; gap: 6px; padding: 8px 12px; background: var(--bg3); flex: none; }
  .images { display: flex; flex-wrap: wrap; gap: 20px; justify-content: center; padding: 24px; }
  figure { margin: 0; text-align: center; max-width: 46%; }
  img { max-width: 100%; max-height: 60vh; background: repeating-conic-gradient(#8883 0 25%, transparent 0 50%) 0 0 / 16px 16px; }
  figcaption { margin-top: 6px; }
</style>
