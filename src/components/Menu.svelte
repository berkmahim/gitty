<script lang="ts">
  import { onMount } from 'svelte'
  import type { MenuItem } from '../lib/store.svelte'
  import { ChevronRight } from '@lucide/svelte'
  import Self from './Menu.svelte'
  let { items, x, y, close, nested = false }: { items: MenuItem[]; x: number; y: number; close: () => void; nested?: boolean } = $props()
  let el: HTMLElement
  let pos = $state({ left: 0, top: 0, ready: false })
  let sub = $state<{ i: number; x: number; y: number } | null>(null)
  const list = $derived(items.filter((m, i) => m !== '-' || (i > 0 && i < items.length - 1 && items[i - 1] !== '-')))
  onMount(() => {
    const z = Number(getComputedStyle(document.body).zoom) || 1
    const [w, h] = [innerWidth / z, innerHeight / z]
    const left = x / z + el.offsetWidth > w - 6 ? Math.max(6, nested ? x / z - el.offsetWidth - 210 : w - el.offsetWidth - 6) : x / z
    pos = { left, top: Math.max(6, Math.min(y / z, h - el.offsetHeight - 6)), ready: true }
    if (!nested) requestAnimationFrame(() => el.querySelector<HTMLElement>('button:not(:disabled)')?.focus())
  })
  function key(e: KeyboardEvent) {
    if (e.key === 'Escape') { e.stopPropagation(); close() }
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return
    e.preventDefault()
    const b = [...el.querySelectorAll<HTMLElement>(':scope > button:not(:disabled)')]
    b[(b.indexOf(document.activeElement as HTMLElement) + (e.key === 'ArrowDown' ? 1 : -1) + b.length) % b.length]?.focus()
  }
  function open(e: Event, i: number) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect()
    sub = { i, x: r.right + 2, y: r.top - 5 }
  }
</script>

{#if !nested}<div class="veil" role="presentation" onpointerdown={close} oncontextmenu={(e) => { e.preventDefault(); close() }}></div>{/if}
<div class="menu" bind:this={el} role="menu" tabindex="-1" style:left="{pos.left}px" style:top="{pos.top}px" style:visibility={pos.ready ? 'visible' : 'hidden'} onkeydown={key}>
  {#each list as m, i (i)}
    {#if m === '-'}<hr />{:else}
      <button role="menuitem" class:danger={m.danger} class:open={sub?.i === i} disabled={m.disabled} onpointerenter={(e) => (m.sub ? open(e, i) : (sub = null))} onclick={(e) => { if (m.sub) return open(e, i); close(); m.run?.() }}>
        <span class="grow">{m.label}</span>{#if m.hint}<small>{m.hint}</small>{/if}{#if m.sub}<ChevronRight size={13} />{/if}
      </button>
    {/if}
  {/each}
</div>
{#if sub}
  {@const m = list[sub.i]}
  {#if m !== '-' && m.sub}{#key sub.i}<Self items={m.sub} x={sub.x} y={sub.y} {close} nested />{/key}{/if}
{/if}

<style>
  .veil { position: fixed; inset: 0; z-index: 70; }
  .menu { position: fixed; z-index: 71; min-width: 210px; max-width: 420px; max-height: calc(100vh - 12px); overflow-y: auto; padding: 5px; border-radius: 8px; background: var(--bg3); border: 1px solid var(--line); box-shadow: var(--shadow); }
  button { display: flex; align-items: center; gap: 12px; width: 100%; min-height: 27px; padding: 3px 10px; border-radius: 5px; }
  button:hover:not(:disabled), button:focus-visible, .open { background: var(--bg4); outline: none; }
  .danger { color: var(--del); }
  small { color: var(--faint); }
  hr { margin: 5px 8px; border: 0; border-top: 1px solid var(--line); }
</style>
