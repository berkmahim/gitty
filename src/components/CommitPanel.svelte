<script lang="ts">
  import { app, openMenu, reveal, t } from '../lib/store.svelte'
  import { applyStash, commitMenu, fileViews, openUrl, stashMenu, webUrl } from '../lib/actions'
  import { copy, full, short } from '../lib/util'
  import { stashName } from '../lib/util'
  import Avatar from './Avatar.svelte'
  import FileRow from './FileRow.svelte'
  import { Copy, Ellipsis, ExternalLink, ShieldCheck, ShieldAlert } from '@lucide/svelte'
  import type { ChangedFile } from '../lib/types'

  const d = $derived(app.detail)
  const subject = $derived(d?.message.split('\n')[0] ?? '')
  const body = $derived(d?.message.split('\n').slice(1).join('\n').trim() ?? '')
  const co = $derived([...(d?.message.matchAll(/^co-authored-by:\s*(.+?)\s*<(.+?)>\s*$/gim) ?? [])].map((m) => ({ name: m[1], email: m[2] })))
  const stash = $derived(app.snap?.stashes.find((s) => s.sha === d?.sha))
  const row = $derived(app.commits.find((c) => c.sha === d?.sha))
  const url = $derived(webUrl())
  const sum = (k: 'added' | 'removed') => d?.files.reduce((n, f) => n + (f[k] ?? 0), 0) ?? 0

  function open(f: ChangedFile) {
    const source = { kind: 'commit' as const, sha: d!.sha }
    app.center = { kind: 'diff', source, file: f.path, old: f.oldPath, list: d!.files.map((x) => ({ path: x.path, old: x.oldPath, source })) }
  }
</script>

{#if d}
  <div class="panel">
    <header>
      <span class="mono faint sel">{short(d.sha)}</span>
      <button class="icon" title={t('SHA’yı kopyala', 'Copy SHA')} onclick={() => copy(d.sha)}><Copy size={13} /></button>
      {#if url && !stash}<button class="icon" title={t('Tarayıcıda aç', 'Open in browser')} onclick={() => openUrl(`${url}/commit/${d.sha}`)}><ExternalLink size={13} /></button>{/if}
      {#if ['G', 'U', 'X', 'Y'].includes(d.signature)}<span class="sig ok" title={d.signer}><ShieldCheck size={14} />{t('İmzalı', 'Signed')}</span>
      {:else if ['B', 'R'].includes(d.signature)}<span class="sig bad"><ShieldAlert size={14} />{t('İmza geçersiz', 'Bad signature')}</span>
      {:else if d.signature === 'E'}<span class="sig faint" title={t('Anahtar bu bilgisayarda yok', 'The key is not on this computer')}><ShieldCheck size={14} />{t('İmza doğrulanamadı', 'Unverified signature')}</span>{/if}
      <span class="grow"></span>
      <button class="icon" aria-label={t('Commit işlemleri', 'Commit actions')} onclick={(e) => (stash ? stashMenu(e, stash) : row && commitMenu(e, row))}><Ellipsis size={15} /></button>
    </header>
    <div class="scroll">
      <h2 class="sel">{stash ? stashName(stash) : subject}</h2>
      {#if body && !stash}<p class="body sel">{body}</p>{/if}
      {#if stash}
        <div class="acts"><button class="btn primary" onclick={() => applyStash(stash, true)}>{t('Uygula ve çıkar', 'Apply and remove')}</button><button class="btn" onclick={() => applyStash(stash, false)}>{t('Uygula', 'Apply')}</button></div>
      {/if}
      <div class="who">
        <Avatar name={d.author} email={d.email} size={34} />
        <div class="grow">
          <div class="cut sel"><strong>{d.author}</strong> <span class="faint">{d.email}</span></div>
          <div class="mute">{full(d.date)}</div>
        </div>
      </div>
      {#if d.committer !== d.author && d.committer !== 'GitHub'}<p class="line mute">{t('Commit’leyen', 'Committed by')} {d.committer}, {full(d.commitDate)}</p>{/if}
      {#each co as c (c.email)}<p class="line"><Avatar name={c.name} email={c.email} size={18} /> {c.name} <span class="faint">{t('birlikte yazdı', 'co-authored')}</span></p>{/each}
      {#if d.parents.length}
        <p class="line mute">{d.parents.length > 1 && !stash ? t('Birleşen commit’ler', 'Parents') : t('Önceki commit', 'Parent')}
          {#each stash ? d.parents.slice(0, 1) : d.parents as p (p)}<button class="link mono" onclick={() => reveal(p)}>{short(p)}</button>{/each}</p>
      {/if}
      {#if d.branches.length && !stash}
        <p class="line mute" title={d.branches.join('\n')}>{t('Şu dallarda', 'On')} {d.branches.slice(0, 4).join(', ')}{#if d.branches.length > 4}{t(` ve ${d.branches.length - 4} dal daha`, ` and ${d.branches.length - 4} more`)}{/if}</p>
      {/if}
      <h3>{t(`${d.files.length} dosya`, `${d.files.length} files`)} <span class="mono"><span class="plus">+{sum('added')}</span> <span class="minus">−{sum('removed')}</span></span></h3>
      <div class="files">
        {#each d.files as f (f.path)}
          <FileRow path={f.path} old={f.oldPath} state={f.status} added={f.added} removed={f.removed} active={app.center?.kind === 'diff' && app.center.file === f.path} onclick={() => open(f)}
            oncontextmenu={(e) => openMenu(e, [...fileViews(f.path, f.status === 'D' ? null : d.sha), { label: t('Bu haliyle görüntüle', 'View at this commit'), disabled: f.status === 'D', run: () => void (app.center = { kind: 'file', path: app.snap!.path, file: f.path, rev: d.sha, mode: 'content' }) }, { label: t('Yolu kopyala', 'Copy path'), run: () => void copy(f.path) }])} />
        {/each}
      </div>
    </div>
  </div>
{/if}

<style>
  .panel { display: flex; flex-direction: column; height: 100%; }
  header { display: flex; align-items: center; gap: 4px; height: 40px; padding: 0 8px 0 16px; flex: none; }
  .scroll { flex: 1; overflow-y: auto; padding: 0 16px 16px; }
  h2 { font-size: 16px; font-weight: 650; line-height: 1.35; overflow-wrap: anywhere; }
  .body { margin-top: 8px; white-space: pre-wrap; overflow-wrap: anywhere; color: var(--mute); }
  .who { display: flex; align-items: center; gap: 10px; margin: 16px 0 10px; }
  .line { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; margin: 4px 0; }
  .link { color: var(--link); }
  .link:hover { text-decoration: underline; }
  h3 { display: flex; justify-content: space-between; margin: 18px 0 6px; font-weight: 650; }
  .files { margin: 0 -10px; }
  .sig { display: inline-flex; align-items: center; gap: 4px; margin-left: 6px; font-size: 12px; }
  .ok { color: var(--add); }
  .bad { color: var(--del); }
  .acts { display: flex; gap: 8px; margin-top: 12px; }
</style>
