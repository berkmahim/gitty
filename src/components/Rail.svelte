<script lang="ts">
  import { app, ask, openMenu, saveWorkspace, switchWorkspace, t, toast, WS_COLORS } from '../lib/store.svelte'
  import { initials } from '../lib/util'
  import { Plus, Settings, ScrollText } from '@lucide/svelte'
  import type { Workspace } from '../lib/types'

  async function create() {
    const v = await ask({
      title: t('Yeni workspace', 'New workspace'),
      body: t('Şirket ve kişisel işlerini ayrı tut. Her workspace’in kendi depoları, commit kimliği ve GitHub hesabı olur.', 'Keep work and personal projects apart. Each workspace has its own repositories, commit identity and GitHub account.'),
      fields: [
        { key: 'name', label: t('Ad', 'Name'), placeholder: t('Şirket', 'Work') },
        { key: 'userName', label: t('Commit adı', 'Commit name'), optional: true, hint: t('Boş bırakırsan genel git ayarın kullanılır.', 'Leave empty to use your global git settings.') },
        { key: 'email', label: t('Commit e-postası', 'Commit email'), optional: true },
      ],
      confirm: t('Workspace oluştur', 'Create workspace'),
    })
    if (!v) return
    const used = app.cfg.workspaces.map((w) => w.color)
    const w: Workspace = {
      id: crypto.randomUUID(), name: v.name.trim(), color: WS_COLORS.find((c) => !used.includes(c)) ?? WS_COLORS[used.length % WS_COLORS.length],
      identity: v.email?.trim() ? { name: v.userName?.trim() || v.name.trim(), email: v.email.trim() } : null, githubUser: null, entries: [],
    }
    await saveWorkspace(w)
    await switchWorkspace(w.id)
  }
  async function remove(w: Workspace) {
    if (app.cfg.workspaces.length === 1) return toast('info', t('En az bir workspace kalmalı', 'At least one workspace must remain'))
    const v = await ask({ title: t(`${w.name} silinsin mi?`, `Delete ${w.name}?`), body: t('Yalnızca listedeki kayıt silinir. Diskteki depolarına dokunulmaz.', 'Only this list is removed. Repositories on disk are not touched.'), confirm: t('Workspace’i sil', 'Delete workspace'), danger: true })
    if (!v) return
    if (w.id === app.cfg.active) await switchWorkspace(app.cfg.workspaces.find((x) => x.id !== w.id)!.id)
    app.cfg.workspaces = app.cfg.workspaces.filter((x) => x.id !== w.id)
    await saveWorkspace(app.ws!)
  }
  const menu = (e: MouseEvent, w: Workspace) =>
    openMenu(e, [
      { label: t('Düzenle…', 'Edit…'), run: async () => { await switchWorkspace(w.id); app.settings = 'workspace' } },
      { label: t('Sil…', 'Delete…'), danger: true, run: () => void remove(w) },
    ])
</script>

<nav aria-label="Workspace">
  {#each app.cfg.workspaces as w (w.id)}
    <button class="ws" class:on={w.id === app.cfg.active} style:--c={w.color} title={w.name} aria-current={w.id === app.cfg.active} onclick={() => switchWorkspace(w.id)} oncontextmenu={(e) => menu(e, w)}>
      <span>{initials(w.name)}</span>
    </button>
  {/each}
  <button class="icon add" title={t('Yeni workspace', 'New workspace')} onclick={create}><Plus size={18} /></button>
  <div class="grow"></div>
  <button class="icon" class:on={app.activity} title={t('Çalıştırılan git komutları', 'Git command log')} onclick={() => (app.activity = !app.activity)}><ScrollText size={17} /></button>
  <button class="icon" title={t('Ayarlar', 'Settings')} onclick={() => (app.settings = 'app')}><Settings size={17} /></button>
</nav>

<style>
  nav { display: flex; flex-direction: column; align-items: center; gap: 8px; width: 56px; flex: none; padding: 8px 0 10px; }
  .ws { position: relative; padding: 3px; border-radius: 12px; }
  .ws span { display: grid; place-items: center; width: 34px; height: 34px; border-radius: 9px; background: var(--bg3); color: var(--mute); font-weight: 700; font-size: 12.5px; }
  .ws:hover span { color: var(--text); background: var(--bg4); }
  .on span, .on:hover span { background: var(--c); color: #1a1a14; }
  .on::before { content: ''; position: absolute; left: -8px; top: 10px; bottom: 10px; width: 3px; border-radius: 0 3px 3px 0; background: var(--c); }
  .add { width: 34px; height: 34px; border: 1px dashed var(--bg4); border-radius: 9px; }
</style>
