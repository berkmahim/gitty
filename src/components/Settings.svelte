<script lang="ts">
  import { api } from '../lib/api'
  import { app, ask, fail, refresh, removeEntry, rescan, run, save, saveWorkspace, t, toast, WS_COLORS } from '../lib/store.svelte'
  import { openFolder } from '../lib/actions'
  import Modal from './Modal.svelte'
  import { FolderGit2, Folder, X } from '@lucide/svelte'

  const tab = $derived(app.settings!)
  const s = $derived(app.cfg.settings)
  const w = $derived(app.ws!)
  const close = () => { save(); app.settings = null }
  let accounts = $state<{ host: string; login: string; active: boolean }[] | null>(null)
  $effect(() => {
    if (tab === 'workspace' && !accounts) api<typeof accounts>('gh_accounts').then((a) => (accounts = a), () => (accounts = []))
  })
  function identity(k: 'name' | 'email', v: string) {
    const n = { name: w.identity?.name ?? '', email: w.identity?.email ?? '', [k]: v }
    w.identity = n.name.trim() || n.email.trim() ? n : null
    void saveWorkspace(w)
  }

  const KEYS = ['user.name', 'user.email', 'commit.gpgsign', 'pull.rebase', 'core.autocrlf']
  let conf = $state<Record<string, { local: string | null; global: string | null }>>({})
  $effect(() => {
    if (tab === 'repo' && app.snap) api<typeof conf>('config_get', { path: app.snap.path, keys: KEYS }).then((c) => (conf = c), fail)
  })
  async function setConf(key: string, value: string) {
    if ((conf[key]?.local ?? '') === value.trim()) return
    await run({ do: 'config-set', key, value: value.trim() || null }, { label: t('Kaydediliyor', 'Saving'), undo: false })
    conf[key].local = value.trim() || null
    toast('ok', t('Kaydedildi', 'Saved'))
  }
  async function lfs() {
    const v = await ask({ title: t('LFS ile izle', 'Track with LFS'), fields: [{ key: 'p', label: t('Desen', 'Pattern'), placeholder: '*.psd' }], confirm: t('İzle', 'Track') })
    if (v) await run({ do: 'lfs-track', pattern: v.p }, { label: 'LFS', done: t('LFS izliyor', 'Tracked with LFS'), undo: false })
  }
</script>

<Modal title={tab === 'app' ? t('Ayarlar', 'Settings') : tab === 'workspace' ? 'Workspace' : t('Depo ayarları', 'Repository settings')} {close} width={600}>
  <div class="tabs" role="tablist">
    <button role="tab" aria-selected={tab === 'app'} class:on={tab === 'app'} onclick={() => (app.settings = 'app')}>{t('Uygulama', 'App')}</button>
    <button role="tab" aria-selected={tab === 'workspace'} class:on={tab === 'workspace'} onclick={() => (app.settings = 'workspace')}>{w.name}</button>
    {#if app.snap}<button role="tab" aria-selected={tab === 'repo'} class:on={tab === 'repo'} onclick={() => (app.settings = 'repo')}>{app.snap.name}</button>{/if}
  </div>

  {#if tab === 'app'}
    <div class="grid">
      <label for="lang">{t('Dil', 'Language')}</label><select id="lang" class="input" bind:value={s.lang} onchange={save}><option value="tr">Türkçe</option><option value="en">English</option></select>
      <label for="theme">{t('Görünüm', 'Appearance')}</label><select id="theme" class="input" bind:value={s.theme} onchange={save}><option value="dark">{t('Koyu', 'Dark')}</option><option value="light">{t('Açık', 'Light')}</option><option value="system">{t('Sisteme uy', 'Match system')}</option></select>
      <label for="zoom">{t('Boyut', 'Size')}</label><select id="zoom" class="input" value={String(s.zoom)} onchange={(e) => { s.zoom = Number(e.currentTarget.value); save() }}>{#each [0.8, 0.9, 1, 1.1, 1.2, 1.3, 1.5, 1.7, 2] as z (z)}<option value={String(z)}>%{Math.round(z * 100)}</option>{/each}</select>
      <label for="pull">{t('Pull düğmesi', 'Pull button')}</label><select id="pull" class="input" bind:value={s.pull} onchange={save}><option value="merge">{t('Gerekirse merge et', 'Merge if needed')}</option><option value="rebase">Rebase</option><option value="ff-only">{t('Yalnızca ileri sar', 'Fast-forward only')}</option></select>
      <label for="fetch">{t('Otomatik fetch', 'Automatic fetch')}</label><select id="fetch" class="input" value={String(s.fetchMin)} onchange={(e) => { s.fetchMin = Number(e.currentTarget.value); save() }}><option value="0">{t('Kapalı', 'Off')}</option>{#each [1, 5, 10, 30] as m (m)}<option value={String(m)}>{t(`${m} dakikada bir`, `Every ${m} min`)}</option>{/each}</select>
      <label for="editor">{t('Editör komutu', 'Editor command')}</label><input id="editor" class="input" bind:value={s.editor} onchange={save} placeholder="code" />
      <span></span><label class="check"><input type="checkbox" bind:checked={s.avatars} onchange={save} />{t('GitHub profil fotoğraflarını göster', 'Show GitHub profile pictures')}</label>
    </div>
  {:else if tab === 'workspace'}
    <div class="grid">
      <label for="wn">{t('Ad', 'Name')}</label><input id="wn" class="input" value={w.name} onchange={(e) => { if (e.currentTarget.value.trim()) { w.name = e.currentTarget.value.trim(); void saveWorkspace(w) } }} />
      <span class="lbl">{t('Renk', 'Colour')}</span><div class="colors">{#each WS_COLORS as c (c)}<button class:on={w.color === c} style:background={c} aria-label={c} onclick={() => { w.color = c; void saveWorkspace(w) }}></button>{/each}</div>
      <label for="in">{t('Commit adı', 'Commit name')}</label><input id="in" class="input" value={w.identity?.name ?? ''} onchange={(e) => identity('name', e.currentTarget.value)} placeholder={t('Genel git ayarı', 'Global git setting')} />
      <label for="ie">{t('Commit e-postası', 'Commit email')}</label><input id="ie" class="input" value={w.identity?.email ?? ''} onchange={(e) => identity('email', e.currentTarget.value)} placeholder={t('Genel git ayarı', 'Global git setting')} />
      <label for="gh">{t('GitHub hesabı', 'GitHub account')}</label>
      <select id="gh" class="input" value={w.githubUser ?? ''} onchange={(e) => { w.githubUser = e.currentTarget.value || null; void saveWorkspace(w) }}><option value="">{t('gh’de etkin olan', 'Whichever is active in gh')}</option>{#each accounts ?? [] as a (a.host + a.login)}<option value={a.login}>{a.login} ({a.host})</option>{/each}{#if w.githubUser && !accounts?.some((a) => a.login === w.githubUser)}<option value={w.githubUser}>{w.githubUser}</option>{/if}</select>
    </div>
    <p class="faint note">{t('Kendi user.email ayarı olan depolar onu kullanmaya devam eder. Başka bir GitHub hesabı eklemek için terminalde “gh auth login” çalıştır.', 'Repositories with their own user.email keep using it. To add another GitHub account, run “gh auth login” in a terminal.')}</p>
    <h3>{t('Depolar ve klasörler', 'Repositories and folders')}</h3>
    {#each w.entries as e (e.path)}
      <div class="entry">{#if e.kind === 'repo'}<FolderGit2 size={15} />{:else}<Folder size={15} />{/if}<span class="cut grow" title={e.path}>{e.path}</span><button class="icon" aria-label={t('Workspace’ten çıkar', 'Remove from workspace')} onclick={() => removeEntry(e.path)}><X size={14} /></button></div>
    {:else}<p class="faint">{t('Henüz bir şey eklenmedi.', 'Nothing added yet.')}</p>{/each}
    <button class="btn small add" onclick={openFolder}>{t('Depo veya klasör ekle', 'Add repository or folder')}</button>
  {:else}
    <p class="faint note">{t('Yalnızca bu depo için geçerlidir. Boş bıraktıkların genel ayardan gelir.', 'These apply to this repository only. Empty fields fall back to your global settings.')}</p>
    <div class="grid">
      {#each KEYS as k (k)}<label for={k} class="mono">{k}</label><input id={k} class="input" value={conf[k]?.local ?? ''} placeholder={conf[k]?.global ?? t('ayarlanmamış', 'not set')} onchange={(e) => setConf(k, e.currentTarget.value)} />{/each}
    </div>
    <h3>Git LFS</h3>
    <div class="line"><button class="btn small" onclick={lfs}>{t('Desen izle…', 'Track a pattern…')}</button><button class="btn small" disabled={!app.snap?.lfs} onclick={() => run({ do: 'lfs-pull' }, { label: 'LFS pull', done: t('LFS dosyaları indirildi', 'LFS files downloaded'), undo: false })}>{t('LFS dosyalarını indir', 'Download LFS files')}</button></div>
  {/if}
  {#snippet footer()}<button class="btn primary" onclick={() => { const was = tab; close(); if (was === 'workspace') void rescan(); else if (app.snap) void refresh() }}>{t('Tamam', 'Done')}</button>{/snippet}
</Modal>

<style>
  .tabs { display: flex; gap: 2px; margin-bottom: 16px; border-bottom: 1px solid var(--line); }
  .tabs button { height: 32px; padding: 0 12px; color: var(--mute); border-bottom: 2px solid transparent; margin-bottom: -1px; }
  .tabs .on { color: var(--text); font-weight: 650; border-color: var(--signal); }
  .grid { display: grid; grid-template-columns: 150px 1fr; gap: 10px 14px; align-items: center; }
  .grid > label:not(.check), .lbl { color: var(--mute); }
  .check { display: flex; align-items: center; gap: 8px; }
  .note { margin: 12px 0; max-width: 70ch; }
  h3 { margin: 18px 0 8px; font-weight: 650; }
  .colors { display: flex; gap: 8px; }
  .colors button { width: 24px; height: 24px; border-radius: 7px; }
  .colors .on { box-shadow: 0 0 0 2px var(--bg2), 0 0 0 4px var(--text); }
  .entry { display: flex; align-items: center; gap: 8px; height: 30px; color: var(--mute); }
  .add { margin-top: 8px; }
  .line { display: flex; gap: 8px; }
</style>
