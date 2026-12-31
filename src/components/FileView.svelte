<script lang="ts">
  import { api } from '../lib/api'
  import { app, fail, reveal, select, t } from '../lib/store.svelte'
  import { ago, base, dirOf, join, short } from '../lib/util'
  import { languageOf, paint } from '../lib/highlight'
  import Avatar from './Avatar.svelte'
  import { X } from '@lucide/svelte'
  import type { Center } from '../lib/store.svelte'
  import type { BlameLine, Commit, Preview } from '../lib/types'

  const c = $derived(app.center as Extract<Center, { kind: 'file' }>)
  let text = $state.raw<Preview | null>(null)
  let blame = $state.raw<BlameLine[] | null>(null)
  let log = $state.raw<Commit[] | null>(null)
  $effect(() => {
    const { path, file, rev, mode } = c
    if (mode === 'content') api<Preview>(rev ? 'read_at' : 'read_file', rev ? { path, rev, file } : { path: join(path, file) }).then((r) => (text = r), fail)
    if (mode === 'blame') api<BlameLine[]>('blame', { path, file, rev }).then((r) => (blame = r), fail)
    if (mode === 'history') api<Commit[]>('file_log', { path, file }).then((r) => (log = r), fail)
  })
  const lang = $derived(languageOf(c.file))
  const modes = $derived([['content', t('İçerik', 'Content')], ['blame', 'Blame'], ['history', t('Geçmiş', 'History')]] as const)
  const age = $derived.by(() => {
    const d = (blame ?? []).map((b) => b.date)
    const a = d.reduce((m, x) => Math.min(m, x), Infinity)
    const z = d.reduce((m, x) => Math.max(m, x), 0)
    return (x: number) => (z === a ? 1 : (x - a) / (z - a))
  })
  const none = (sha: string) => /^0+$/.test(sha)
  async function openAt(x: Commit) {
    const file = c.file
    await select(x.sha)
    const d = app.detail
    if (!d || d.sha !== x.sha) return
    // The file may have had another name back then.
    const f = d.files.find((f) => f.path === file) ?? d.files.find((f) => base(f.path) === base(file)) ?? d.files[0]
    const source = { kind: 'commit' as const, sha: x.sha }
    if (f) app.center = { kind: 'diff', source, file: f.path, old: f.oldPath, list: d.files.map((y) => ({ path: y.path, old: y.oldPath, source })) }
  }
</script>

<header>
  <span class="cut"><strong>{base(c.file)}</strong> <span class="faint">{dirOf(c.file)}{c.rev ? ` @ ${short(c.rev)}` : ''}</span></span>
  <span class="grow"></span>
  <div class="seg">{#each modes as [m, n] (m)}<button class:on={c.mode === m} onclick={() => (app.center = { ...c, mode: m })}>{n}</button>{/each}</div>
  <button class="icon" title={t('Kapat (Esc)', 'Close (Esc)')} onclick={() => (app.center = null)}><X size={16} /></button>
</header>
<div class="scroll">
  {#if c.mode === 'content' && text}
    {#if text.kind === 'image'}<div class="empty"><img src={text.url} alt={base(c.file)} /></div>
    {:else if text.kind === 'binary'}<div class="empty"><p>{t('İkili dosya, içeriği gösterilemiyor.', 'Binary file, contents not shown.')}</p></div>
    {:else}<div class="code">{#each text.text.split('\n') as l, i (i)}<span class="n">{i + 1}</span><code>{@html paint(l, lang)}</code>{/each}</div>{/if}
  {:else if c.mode === 'blame' && blame}
    <div class="code blame">
      {#each blame as b, i (i)}
        {@const first = i === 0 || blame[i - 1].sha !== b.sha}
        <button class="who" class:first style:--age={age(b.date)} disabled={none(b.sha)} title={`${b.summary}\n${b.author}, ${ago(b.date)}`} onclick={() => reveal(b.sha)}>
          {#if first}{#if none(b.sha)}<span class="cut grow">{t('Henüz commit’lenmedi', 'Not committed yet')}</span>{:else}<Avatar name={b.author} size={15} /><span class="cut grow">{b.summary}</span><small>{ago(b.date)}</small>{/if}{/if}
        </button><span class="n">{b.line}</span><code>{@html paint(b.text, lang)}</code>
      {/each}
    </div>
  {:else if c.mode === 'history' && log}
    {#each log as x (x.sha)}
      <button class="entry" onclick={() => openAt(x)}><Avatar name={x.author} email={x.email} size={24} /><span class="grow cut">{x.subject}<br /><small class="mute">{x.author}, {ago(x.date)}</small></span><span class="mono faint">{short(x.sha)}</span></button>
    {:else}<div class="empty"><p>{t('Bu dosyanın commit geçmişi yok.', 'This file has no commit history.')}</p></div>{/each}
  {/if}
</div>

<style>
  header { display: flex; align-items: center; gap: 6px; height: 40px; padding: 0 8px 0 14px; border-bottom: 1px solid var(--line); flex: none; }
  .seg { display: flex; padding: 2px; border-radius: 7px; background: var(--bg1); }
  .seg button { height: 22px; padding: 0 10px; border-radius: 5px; color: var(--mute); }
  .seg .on { background: var(--bg4); color: var(--text); }
  .scroll { flex: 1; overflow: auto; }
  .code { display: grid; grid-template-columns: 52px 1fr; min-width: max-content; padding: 6px 0 20px; font: 400 12.5px/20px var(--mono); tab-size: 4; }
  .blame { grid-template-columns: 300px 48px 1fr; }
  .n { padding-right: 10px; text-align: right; color: var(--faint); font-size: 11px; }
  code { font: inherit; white-space: pre; padding: 0 12px; -webkit-user-select: text; user-select: text; }
  .who { display: flex; align-items: center; gap: 6px; height: 20px; padding: 0 8px; font: 400 12px/20px 'Overpass Variable'; color: var(--mute); overflow: hidden; border-left: 4px solid color-mix(in srgb, var(--signal) calc(var(--age) * 100%), var(--bg4)); opacity: 1; }
  .who.first { box-shadow: 0 -1px var(--line); }
  .who:hover { color: var(--text); background: var(--bg3); }
  .who small { color: var(--faint); flex: none; }
  .entry { display: flex; align-items: center; gap: 10px; width: 100%; padding: 8px 14px; border-bottom: 1px solid var(--line); }
  .entry:hover { background: var(--bg3); }
  img { max-width: 80%; max-height: 70vh; }
</style>
