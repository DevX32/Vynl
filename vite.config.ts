import { defineConfig } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'
import { resolve } from 'path'

export default defineConfig({
  root: 'web',
  envDir: resolve('.'),
  plugins: [svelte()],
  resolve: {
    alias: {
      '@lib': resolve('./web/src/lib'),
      '@components': resolve('./web/src/components'),
      '@state': resolve('./web/src/state')
    }
  },
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    cssMinify: 'lightningcss',
    chunkSizeWarningLimit: 600,
    rollupOptions: {
      input: {
        index: resolve('./web/index.html')
      },
      output: {
        manualChunks(id) {
          if (id.includes('@tauri-apps')) return 'vendor-tauri'
          if (id.includes('lucide-svelte')) return 'vendor-icons'
        }
      }
    }
  },
  server: {
    port: 5173,
    strictPort: true
  }
})
