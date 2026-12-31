import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vite'

export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  build: { target: 'safari15', chunkSizeWarningLimit: 1200 },
  server: {
    port: 1420,
    strictPort: true,
    watch: { ignored: ['**/target/**'] },
    // Browser development without the app shell: `npm run bridge` next to `npm run dev`.
    proxy: { '/call': 'http://127.0.0.1:7421' },
  },
})
