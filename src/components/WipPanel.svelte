<script lang="ts">
  import { api } from '../lib/api'
  import { app, push, run, t } from '../lib/store.svelte'
  import { discard, fileMenu, stage, unstage } from '../lib/actions'
  import FileRow from './FileRow.svelte'
  import Avatar from './Avatar.svelte'
  import { Minus, Plus, Trash2 } from '@lucide/svelte'
  import type { FileStatus, Source } from '../lib/types'

  const s = $derived(app.snap!)
  const path = $derived(s.path)
  const draft = $derived(app.drafts[path] ?? { subject: '', body: '', amend: false })
  function set(p: Partial<typeof draft>) {
    app.drafts[path] = { ...draft, ...p }
  }
  // A merge or squash brings its own message.
  $effect(() => {
    const m = s.operation?.message
    if (m && !app.drafts[path]) {
      const [a, ...b] = m.split('\n')
      app.drafts[path] = { subject: a, body: b.join('\n').trim(), amend: false }
    }
  })
  let signoff = $state(false)
  let skipHooks = $state(false)
  let picked = $state<string[]>([])
  let who = $state<{ name: string; email: string } | null>(null)
  $effect(() => {
    const id = app.ws?.identity
    void s.signature
    api<Record<string, { local: string | null; global: string | null }>>('config_get', { path, keys: ['user.name', 'user.email'] }).then((c) => {
      const email = c['user.email'].local ?? id?.email ?? c['user.email'].global
      const name = (c['user.email'].local ? c['user.name'].local : id?.name) ?? c['user.name'].local ?? c['user.name'].global
      who = email ? { name: name ?? email, email } : null
    }, () => {})
  })

  async function amend(on: boolean) {
    if (on) {
      const m = (await api<string | null>('last_message', { path })) ?? ''
      const [a, ...b] = m.split('\n')
      set({ amend: true, subject: draft.subject || a, body: draft.body || b.join('\n').trim() })
    } else set({ amend: false, subject: '', body: '' })
  }
  const ready = $derived(!!draft.subject.trim() && !app.conflicts.length && (app.staged.length > 0 || draft.amend || app.unstaged.length > 0 || s.operation?.kind === 'merge'))
  // With nothing staged, committing everything is what people mean. A merge is the exception: it may legitimately add nothing.
  const all = $derived(!app.staged.length && app.unstaged.length > 0 && !draft.amend && s.operation?.kind !== 'merge')
  async function commit(andPush = false) {
    if (!ready) return
    if (all && !(await run({ do: 'stage-all' }, { label: t('Hazırlanıyor', 'Staging'), undo: false }))) return
    const message = draft.subject.trim() + (draft.body.trim() ? '\n\n' + draft.body.trim() : '')
    const p = path
    const r = await run({ do: 'commit', message, amend: draft.amend, signoff, noVerify: skipHooks }, { label: t(`Commit: ${draft.subject.trim()}`, `Commit: ${draft.subject.trim()}`), done: draft.amend ? t('Son commit güncellendi', 'Last commit updated') : t('Commit atıldı', 'Committed') })
    if (!r) return
    delete app.drafts[p]
    skipHooks = false
    if (andPush) await push()
  }

  const stagedSource: Source = { kind: 'staged' }
  const source = (f: FileStatus): Source => ({ kind: f.work === '?' ? 'untracked' : 'unstaged' })
  function open(e: MouseEvent, f: FileStatus, staged: boolean) {
    const key = (staged ? 's:' : 'u:') + f.path
    if (e.metaKey || e.ctrlKey) {
      picked = picked.includes(key) ? picked.filter((x) => x !== key) : [...picked, key]
      return
    }
    if (e.shiftKey && picked.length) {
      const keys = (staged ? app.staged : app.unstaged).map((x) => (staged ? 's:' : 'u:') + x.path)
      const [a, b] = [keys.indexOf(picked[picked.length - 1]), keys.indexOf(key)].sort((x, y) => x - y)
      if (a >= 0) {
        picked = keys.slice(a, b + 1)
        return
      }
    }
    picked = [key]
    const list = [...app.unstaged.map((x) => ({ path: x.path, old: x.oldPath, source: source(x) })), ...app.staged.map((x) => ({ path: x.path, old: x.oldPath, source: stagedSource }))]
    app.center = { kind: 'diff', source: staged ? stagedSource : source(f), file: f.path, old: staged ? f.oldPath : null, list }
  }
  const group = (staged: boolean) => (staged ? app.staged : app.unstaged).filter((f) => picked.includes((staged ? 's:' : 'u:') + f.path))
  const target = (f: FileStatus, staged: boolean) => (group(staged).includes(f) ? group(staged) : [f])
  const active = (f: FileStatus, staged: boolean) => app.center?.kind === 'diff' && app.center.file === f.path && (app.center.source.kind === 'staged') === staged
  const left = $derived(72 - draft.subject.length)
</script>

{#snippet list(files: FileStatus[], staged: boolean)}
  {#each files as f (f.path)}
    <FileRow path={f.path} old={staged ? f.oldPath : null} state={staged ? f.index : f.work} active={active(f, staged)} picked={picked.includes((staged ? 's:' : 'u:') + f.path)} onclick={(e) => open(e, f, staged)}
      ondblclick={() => (staged ? unstage([f.path]) : stage([f.path]))} oncontextmenu={(e) => fileMenu(e, f, staged, group(staged))}>
      {#snippet actions()}
        {#if staged}
          <button class="icon mini" title={t('Hazırdan çıkar', 'Unstage')} onclick={(e) => { e.stopPropagation(); void unstage(target(f, true).map((x) => x.path)) }}><Minus size={14} /></button>
        {:else}
          <button class="icon mini" title={t('Değişiklikleri at', 'Discard changes')} onclick={(e) => { e.stopPropagation(); void discard(target(f, false)) }}><Trash2 size={13} /></button>
          <button class="icon mini" title={t('Hazırla', 'Stage')} onclick={(e) => { e.stopPropagation(); void stage(target(f, false).map((x) => x.path)) }}><Plus size={14} /></button>
        {/if}
      {/snippet}
    </FileRow>
  {/each}
{/snippet}

<div class="panel">
  <div class="lists">
    {#if app.conflicts.length}
      <section class="fit">
        <header><strong class="minus">{t('Çakışanlar', 'Conflicts')}</strong><span class="count">{app.conflicts.length}</span></header>
        <div class="files">
          {#each app.conflicts as f (f.path)}<FileRow path={f.path} state="!" active={app.center?.kind === 'conflict' && app.center.file === f.path} onclick={() => (app.center = { kind: 'conflict', file: f.path })} />{/each}
        </div>
      </section>
    {/if}
    <section>
      <header><strong>{t('Bekleyen değişiklikler', 'Unstaged')}</strong><span class="count">{app.unstaged.length}</span><span class="grow"></span>
        {#if app.unstaged.length}<button class="icon mini" title={t('Tümünü at', 'Discard all')} onclick={() => discard(app.unstaged)}><Trash2 size={13} /></button><button class="btn small" onclick={() => run({ do: 'stage-all' }, { label: t('Hazırlanıyor', 'Staging'), undo: false })} disabled={app.conflicts.length > 0}>{t('Tümünü hazırla', 'Stage all')}</button>{/if}
      </header>
      <div class="files">{@render list(app.unstaged, false)}
        {#if !app.unstaged.length}<p class="none">{app.staged.length ? t('Her şey hazır.', 'Everything is staged.') : t('Değişiklik yok.', 'No changes.')}</p>{/if}
        {#if s.status.truncated}<p class="none">{t('İlk 5000 dosya gösteriliyor.', 'Showing the first 5000 files.')}</p>{/if}
      </div>
    </section>
    <section>
      <header><strong>{t('Commit’e hazır', 'Staged')}</strong><span class="count">{app.staged.length}</span><span class="grow"></span>
        {#if app.staged.length}<button class="btn small" onclick={() => run({ do: 'unstage-all' }, { label: t('Geri çekiliyor', 'Unstaging'), undo: false })}>{t('Tümünü çıkar', 'Unstage all')}</button>{/if}
      </header>
      <div class="files">{@render list(app.staged, true)}
        {#if !app.staged.length && app.unstaged.length}<p class="none">{t('Dosyaların yanındaki + ile seç. Hiçbirini seçmezsen commit hepsini alır.', 'Pick files with +. If you pick none, the commit takes everything.')}</p>{/if}
      </div>
    </section>
  </div>
  <form onsubmit={(e) => { e.preventDefault(); void commit() }}>
    <div class="subject">
      <input class="input" value={draft.subject} oninput={(e) => set({ subject: e.currentTarget.value })} placeholder={t('Ne değişti?', 'What changed?')} aria-label={t('Commit başlığı', 'Commit subject')} onkeydown={(e) => { if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) void commit() }} />
      {#if left < 22}<small class:minus={left < 0}>{left}</small>{/if}
    </div>
    <textarea class="input" rows="3" value={draft.body} oninput={(e) => set({ body: e.currentTarget.value })} placeholder={t('Açıklama (isteğe bağlı)', 'Description (optional)')} aria-label={t('Commit açıklaması', 'Commit description')} onkeydown={(e) => { if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) void commit() }}></textarea>
    <div class="opts">
      <label><input type="checkbox" checked={draft.amend} disabled={!s.status.head.sha} onchange={(e) => amend(e.currentTarget.checked)} />{t('Son commit’i düzelt', 'Amend')}</label>
      <label><input type="checkbox" bind:checked={signoff} />Sign-off</label>
      <label title={t('pre-commit ve commit-msg hook’larını bu commit için atla', 'Skip pre-commit and commit-msg hooks for this commit')}><input type="checkbox" bind:checked={skipHooks} />{t('Hook’ları atla', 'Skip hooks')}</label>
    </div>
    {#if who}<div class="who mute"><Avatar name={who.name} email={who.email} size={18} /><span class="cut">{who.name} <span class="faint">{who.email}</span></span></div>{/if}
    <div class="go">
      <button class="btn primary grow" disabled={!ready || !!app.busy} title="⌘↵">
        {draft.amend ? t('Commit’i güncelle', 'Update commit') : s.operation?.kind === 'merge' ? t('Birleştirmeyi tamamla', 'Complete merge') : !all ? t(`${app.staged.length} dosyayı commit et`, `Commit ${app.staged.length} files`) : t(`Tümünü commit et (${app.unstaged.length})`, `Commit all (${app.unstaged.length})`)}
      </button>
      <button type="button" class="btn" disabled={!ready || !!app.busy || !s.status.head.branch} onclick={() => commit(true)}>{t('ve push', 'and push')}</button>
    </div>
  </form>
</div>

<style>
  .panel { display: flex; flex-direction: column; height: 100%; }
  .lists { flex: 1; min-height: 0; display: flex; flex-direction: column; }
  section { flex: 1; min-height: 0; display: flex; flex-direction: column; }
  section + section { border-top: 1px solid var(--line); }
  .fit { flex: 0 1 auto; max-height: 40%; }
  header { display: flex; align-items: center; gap: 6px; height: 38px; padding: 0 10px 0 16px; flex: none; }
  .files { flex: 1; overflow-y: auto; padding: 0 6px 6px; }
  .none { padding: 4px 10px; color: var(--faint); }
  .mini { width: 22px; height: 22px; }
  form { display: flex; flex-direction: column; gap: 8px; padding: 12px; border-top: 1px solid var(--line); flex: none; }
  .subject { position: relative; }
  .subject small { position: absolute; right: 8px; top: 7px; color: var(--faint); background: var(--bg1); padding-left: 4px; }
  .subject small.minus { color: var(--del); }
  .opts { display: flex; flex-wrap: wrap; gap: 4px 14px; font-size: 12px; color: var(--mute); }
  .opts label { display: flex; align-items: center; gap: 5px; }
  .who { display: flex; align-items: center; gap: 6px; font-size: 12px; min-width: 0; }
  .go { display: flex; gap: 6px; }
</style>
