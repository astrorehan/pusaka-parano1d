import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'
import { resolve } from 'node:path'

export default defineConfig({
  plugins: [react()],
  build: {
    license: { fileName: 'licenses/web.md' },
    rollupOptions: {
      input: {
        main: resolve('index.html'),
        demo: resolve('demo/index.html'),
        proof: resolve('proof/index.html'),
        downloads: resolve('downloads/index.html'),
      },
    },
  },
  server: {
    host: '127.0.0.1',
    port: 1420,
    strictPort: true,
    watch: { ignored: ['**/src-tauri/**'] },
  },
})
