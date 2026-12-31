<script lang="ts">
  import { base, dirOf, stateClass, stateName } from '../lib/util'
  import type { Snippet } from 'svelte'
  let { path, old = null, state, active = false, picked = false, added = null, removed = null, onclick, oncontextmenu, ondblclick, actions }: {
    path: string; old?: string | null; state: string; active?: boolean; picked?: boolean; added?: number | null; removed?: number | null
    onclick: (e: MouseEvent) => void; oncontextmenu?: (e: MouseEvent) => void; ondblclick?: () => void; actions?: Snippet
  } = $props()
</script>

<div class="row" class:active class:picked role="button" tabindex="0" title={old ? `${old} → ${path}` : path} {onclick} {oncontextmenu} {ondblclick} onkeydown={(e) => { if (e.key === 'Enter') onclick(e as unknown as MouseEvent) }}>
  <span class="state {stateClass(state)}" title={stateName(state)}>{state === '?' ? '+' : state}</span>
  <span class="file cut"><span>{base(path)}</span>{#if dirOf(path)}<small class="faint dir">{dirOf(path)}</small>{/if}</span>
  {#if added !== null || removed !== null}<span class="stat mono">{#if added}<span class="plus">+{added}</span>{/if}{#if removed}<span class="minus">−{removed}</span>{/if}</span>{/if}
  {#if actions}<span class="acts">{@render actions()}</span>{/if}
</div>

<style>
  .row { display: flex; align-items: center; gap: 7px; height: 27px; padding: 0 8px 0 10px; border-radius: 5px; }
  .row:hover { background: var(--bg3); }
  .picked, .active { background: var(--bg4); }
  .file { flex: 1; }
  .dir { margin-left: 7px; }
  .stat { display: flex; gap: 5px; font-size: 11px; flex: none; }
  .acts { display: none; gap: 1px; flex: none; }
  .row:hover .acts, .row:focus-within .acts { display: flex; }
</style>
