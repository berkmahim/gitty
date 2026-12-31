<script lang="ts">
  import { api } from '../lib/api'
  import { app, dialog, dropToast, menu, rebasing, toasts, t } from '../lib/store.svelte'
  import Dialog from './Dialog.svelte'
  import Menu from './Menu.svelte'
  import Palette from './Palette.svelte'
  import Rebase from './Rebase.svelte'
  import Settings from './Settings.svelte'
  import Activity from './Activity.svelte'
  import { CircleAlert, CircleCheck, Info, X } from '@lucide/svelte'
</script>

{#if app.settings}<Settings />{/if}
{#if app.activity}<Activity />{/if}
{#if rebasing.now}<Rebase />{/if}
{#if app.palette}<Palette />{/if}
{#if dialog.now}{#key dialog.now}<Dialog />{/key}{/if}
{#if menu.now}{#key menu.now}<Menu items={menu.now.items} x={menu.now.x} y={menu.now.y} close={() => (menu.now = null)} />{/key}{/if}

<div class="stack" aria-live="polite">
  {#if app.busy}
    <div class="toast"><span class="train"></span><div class="grow"><strong>{app.busy.label}</strong>{#if app.busy.text}<p class="mono cut">{app.busy.text}</p>{/if}</div>
      {#if app.busy.op}<button class="btn small" onclick={() => api('cancel', { id: app.busy!.op })}>{t('İptal', 'Cancel')}</button>{/if}</div>
  {/if}
  {#each toasts as x (x.id)}
    <div class="toast {x.kind}">
      <span class="i">{#if x.kind === 'ok'}<CircleCheck size={17} />{:else if x.kind === 'error'}<CircleAlert size={17} />{:else}<Info size={17} />{/if}</span>
      <div class="grow"><strong>{x.title}</strong>{#if x.detail}<p class="sel">{x.detail}</p>{/if}
        {#if x.action}<button class="btn small" onclick={() => { x.action!.run(); dropToast(x.id) }}>{x.action.label}</button>{/if}</div>
      <button class="icon" aria-label={t('Kapat', 'Dismiss')} onclick={() => dropToast(x.id)}><X size={14} /></button>
    </div>
  {/each}
</div>

<style>
  .stack { position: fixed; left: 72px; bottom: 16px; z-index: 60; display: flex; flex-direction: column; gap: 8px; width: 400px; pointer-events: none; }
  .toast { display: flex; align-items: flex-start; gap: 10px; padding: 11px 10px 11px 14px; border-radius: 8px; background: var(--bg3); box-shadow: var(--shadow); pointer-events: auto; border: 1px solid var(--line); }
  strong { font-weight: 600; overflow-wrap: anywhere; }
  p { margin-top: 3px; color: var(--mute); max-height: 180px; overflow: auto; white-space: pre-wrap; overflow-wrap: anywhere; font-size: 12px; }
  p.cut { white-space: nowrap; overflow: hidden; }
  .i { display: grid; padding-top: 1px; }
  .ok .i { color: var(--add); } .error .i { color: var(--del); } .info .i { color: var(--link); }
  .toast .btn { background: var(--bg4); }
  .grow .btn { margin-top: 7px; }
  .icon { width: 20px; height: 20px; }
  /* A dot travelling along a short line: something is on its way. */
  .train { position: relative; width: 30px; height: 18px; flex: none; }
  .train::before { content: ''; position: absolute; left: 0; right: 0; top: 8px; height: 3px; border-radius: 2px; background: var(--bg4); }
  .train::after { content: ''; position: absolute; top: 5px; left: 0; width: 9px; height: 9px; border-radius: 50%; background: var(--signal); animation: ride 1.1s ease-in-out infinite alternate; }
  @keyframes ride { to { left: 21px; } }
</style>
