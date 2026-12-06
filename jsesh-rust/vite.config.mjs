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
      allow: [
        path.resolve(__dirname, '.'),
      ],
    },
  },
  build: {
    outDir: 'dist',
  }
})
