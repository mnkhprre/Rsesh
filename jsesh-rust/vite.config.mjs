import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'
import { fileURLToPath } from 'node:url'
import path from 'node:path'

const __dirname = path.dirname(fileURLToPath(import.meta.url))

export default defineConfig({
  plugins: [vue()],
  server: {
    port: 5173,
    fs: {
      // Allow serving glyph data from the jsesh-js workspace (file: deps outside root)
      allow: [
        path.resolve(__dirname, '.'),
        path.resolve(__dirname, '../jsesh-js'),
      ],
    },
  },
  build: {
    outDir: 'dist',
  }
})
