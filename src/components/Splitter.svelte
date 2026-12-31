<script lang="ts">
  import { app, save } from '../lib/store.svelte'
  let { value, min, max, set, vertical = false, reverse = false }: { value: number; min: number; max: number; set: (v: number) => void; vertical?: boolean; reverse?: boolean } = $props()

  function down(e: PointerEvent) {
    const el = e.currentTarget as HTMLElement
    el.setPointerCapture(e.pointerId)
    const at = vertical ? e.clientY : e.clientX
    const from = value
    const move = (m: PointerEvent) => {
      const d = ((vertical ? m.clientY : m.clientX) - at) / app.cfg.settings.zoom
      set(Math.round(Math.min(max, Math.max(min, from + (reverse ? -d : d)))))
    }
    el.addEventListener('pointermove', move)
    el.addEventListener('pointerup', () => { el.removeEventListener('pointermove', move); save() }, { once: true })
  }
</script>

<div class:vertical role="separator" aria-orientation={vertical ? 'horizontal' : 'vertical'} onpointerdown={down}></div>

<style>
  div { flex: none; width: 5px; margin: 0 -2px; z-index: 3; cursor: col-resize; position: relative; }
  div::after { content: ''; position: absolute; inset: 0 2px; background: var(--line); }
  div:hover::after { inset: 0 1px; background: var(--signal); }
  .vertical { width: auto; height: 5px; margin: -2px 0; cursor: row-resize; }
  .vertical::after { inset: 2px 0; }
  .vertical:hover::after { inset: 1px 0; }
</style>
