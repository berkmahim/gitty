<script lang="ts">
  import { app } from '../lib/store.svelte'
  import { hue, initials } from '../lib/util'
  let { name, email = '', size = 20 }: { name: string; email?: string; size?: number } = $props()
  const url = $derived.by(() => {
    if (!app.cfg.settings.avatars) return null
    const id = email.match(/^(\d+)\+.*@users\.noreply\.github\.com$/)?.[1]
    return app.avatars[email] ?? (id ? `https://avatars.githubusercontent.com/u/${id}?s=64` : null)
  })
  let broken = $state<string | null>(null)
</script>

<span class="a" style:width="{size}px" style:height="{size}px" style:font-size="{size * 0.4}px" style:--h={hue(email || name)} title={email ? `${name} <${email}>` : name}>
  {#if url && url !== broken}<img src={url} alt="" onerror={() => (broken = url)} />{:else}{initials(name)}{/if}
</span>

<style>
  .a { display: inline-grid; place-items: center; flex: none; border-radius: 50%; overflow: hidden; background: hsl(var(--h) 38% 42%); color: #fff; font-weight: 700; line-height: 1; letter-spacing: -0.02em; }
  img { width: 100%; height: 100%; object-fit: cover; }
</style>
