import { vitePreprocess } from '@sveltejs/vite-plugin-svelte'

// Still supported in Svelte 5, which the lockfile pins; revisit when moving to 6.
const later = new Set(['class_directive_deprecated', 'const_tag_deprecated', 'action_deprecated'])
export default { preprocess: vitePreprocess(), compilerOptions: { warningFilter: (w) => !later.has(w.code) } }
