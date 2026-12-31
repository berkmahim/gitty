<script lang="ts">
  import { api } from '../lib/api'
  import { app, t } from '../lib/store.svelte'
  import { base, copy } from '../lib/util'
  import { Copy, X } from '@lucide/svelte'
  import type { LogEntry } from '../lib/types'
  let list = $state.raw<LogEntry[]>([])
  $effect(() => {
    const load = () => api<LogEntry[]>('activity').then((l) => (list = l), () => {})
    void load()
    const i = setInterval(load, 1000)
    return () => clearInterval(i)
  })
</script>

<aside>
  <header><strong class="grow">{t('Çalıştırılan komutlar', 'Commands run')}</strong><button class="icon" aria-label={t('Kapat', 'Close')} onclick={() => (app.activity = false)}><X size={16} /></button></header>
  <div>
    {#each list as l (l.id)}
      <details>
        <summary><span class="dot" class:bad={!l.ok}></span><span class="mono cut grow">{l.command}</span><small>{base(l.dir)}, {l.ms} ms</small></summary>
        <pre class="sel">{l.output || t('Çıktı yok.', 'No output.')}</pre>
        <button class="btn small" onclick={() => copy(l.command)}><Copy size={12} />{t('Komutu kopyala', 'Copy command')}</button>
      </details>
    {:else}<p>{t('Gitty deponda bir şey değiştirdiğinde çalıştırdığı git komutu burada görünür.', 'When Gitty changes a repository, the exact git command shows up here.')}</p>{/each}
  </div>
</aside>

<style>
  aside { position: fixed; left: 56px; right: 0; bottom: 0; height: 38vh; z-index: 40; display: flex; flex-direction: column; background: var(--bg1); border-top: 1px solid var(--line); box-shadow: var(--shadow); }
  header { display: flex; align-items: center; height: 38px; padding: 0 8px 0 16px; flex: none; }
  aside > div { flex: 1; overflow-y: auto; padding: 0 8px 10px; }
  summary { display: flex; align-items: center; gap: 9px; height: 27px; padding: 0 8px; border-radius: 5px; }
  summary:hover { background: var(--bg3); }
  small { color: var(--faint); flex: none; }
  .dot { width: 7px; height: 7px; border-radius: 50%; background: var(--add); flex: none; }
  .bad { background: var(--del); }
  pre { margin: 4px 8px 6px 24px; padding: 8px 10px; border-radius: 6px; background: var(--bg2); font: 400 12px/18px var(--mono); white-space: pre-wrap; overflow-wrap: anywhere; }
  details .btn { margin: 0 0 8px 24px; }
  p { padding: 10px 8px; color: var(--faint); }
</style>
