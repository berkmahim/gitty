<script lang="ts">
  import { api } from '../lib/api'
  import { app, fail, openMenu, reveal, run, t } from '../lib/store.svelte'
  import { checkout, newBranch } from '../lib/actions'
  import { ago, short } from '../lib/util'
  import type { Reflog } from '../lib/types'
  let list = $state.raw<Reflog[] | null>(null)
  $effect(() => {
    void app.snap!.signature
    api<Reflog[]>('reflog', { path: app.snap!.path }).then((r) => (list = r), fail)
  })
  const menu = (e: MouseEvent, r: Reflog) => openMenu(e, [
    { label: t('Grafikte göster', 'Show in graph'), run: () => void reveal(r.sha) },
    { label: t('Buradan yeni dal…', 'New branch from here…'), run: () => void newBranch(r.sha, short(r.sha)) },
    { label: t('Bu noktaya geç (detached)', 'Check out (detached)'), run: () => void checkout(r.sha, 'commit') },
    { label: t('Dalı buraya sıfırla (değişiklikleri koru)', 'Reset branch here (keep changes)'), run: () => void run({ do: 'reset', target: r.sha, mode: 'keep' }, { label: t('Sıfırlanıyor', 'Resetting'), done: t(`${short(r.sha)} noktasındasın`, `Reset to ${short(r.sha)}`) }) },
  ])
</script>

<div class="wrap">
  <p class="mute">{t('HEAD’in geçtiği her nokta. Kaybolduğunu sandığın commit’leri buradan geri getirebilirsin: sağ tıklayıp yeni dal aç.', 'Every place HEAD has been. Bring back commits you thought were lost: right-click one and create a branch.')}</p>
  {#each list ?? [] as r (r.selector)}
    <div class="row" role="button" tabindex="0" onclick={(e) => menu(e, r)} oncontextmenu={(e) => menu(e, r)} onkeydown={() => {}}>
      <span class="mono faint sha">{short(r.sha)}</span><span class="act">{r.action.split(':')[0]}</span><span class="cut grow">{r.action.split(':').slice(1).join(':').trim() || r.subject}</span><span class="faint">{ago(r.date)}</span>
    </div>
  {:else}{#if list}<p class="faint">{t('Kayıt yok.', 'No entries.')}</p>{/if}{/each}
</div>

<style>
  .wrap { flex: 1; overflow-y: auto; padding: 14px 18px; }
  p { margin-bottom: 10px; max-width: 78ch; }
  .row { display: flex; gap: 14px; align-items: center; height: 31px; padding: 0 10px; border-radius: 5px; }
  .row:hover { background: var(--bg3); }
  .sha { width: 62px; }
  .act { width: 130px; font-weight: 600; }
</style>
