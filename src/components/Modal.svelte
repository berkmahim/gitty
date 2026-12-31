<script lang="ts">
  import { onMount, type Snippet } from 'svelte'
  let { title, close, width = 460, children, footer }: { title: string; close: () => void; width?: number; children: Snippet; footer?: Snippet } = $props()
  let el: HTMLElement
  onMount(() => {
    const before = document.activeElement as HTMLElement | null
    ;(el.querySelector<HTMLElement>('input:not([type=checkbox]), textarea, select') ?? el.querySelector<HTMLElement>('.btn.primary, .btn'))?.focus()
    return () => before?.focus?.()
  })
  function key(e: KeyboardEvent) {
    if (e.key === 'Escape') { e.stopPropagation(); close() }
    if (e.key !== 'Tab') return
    const f = [...el.querySelectorAll<HTMLElement>('button:not(:disabled), input:not(:disabled), textarea, select')]
    const [a, z] = [f[0], f[f.length - 1]]
    if (e.shiftKey && document.activeElement === a) { e.preventDefault(); z.focus() }
    else if (!e.shiftKey && document.activeElement === z) { e.preventDefault(); a.focus() }
  }
</script>

<div class="veil" role="presentation" onpointerdown={(e) => e.target === e.currentTarget && close()}>
  <div class="box" bind:this={el} role="dialog" aria-modal="true" aria-label={title} tabindex="-1" style:width="{width}px" onkeydown={key}>
    <h2>{title}</h2>
    <div class="body">{@render children()}</div>
    {#if footer}<footer>{@render footer()}</footer>{/if}
  </div>
</div>

<style>
  .veil { position: fixed; inset: 0; z-index: 50; display: grid; place-items: center; background: #0008; }
  .box { display: flex; flex-direction: column; max-width: calc(100vw - 40px); max-height: calc(100vh - 60px); border-radius: 10px; background: var(--bg2); box-shadow: var(--shadow); outline: none; }
  h2 { padding: 20px 22px 0; font-size: 17px; font-weight: 650; line-height: 1.3; overflow-wrap: anywhere; }
  .body { padding: 10px 22px 4px; overflow-y: auto; }
  footer { display: flex; justify-content: flex-end; gap: 8px; padding: 14px 22px 18px; }
</style>
