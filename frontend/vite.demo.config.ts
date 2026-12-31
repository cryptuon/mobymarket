import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'
import tailwindcss from '@tailwindcss/vite'
import { resolve } from 'path'

export default defineConfig({
  plugins: [vue(), tailwindcss()],

  resolve: {
    alias: {
      '@components': resolve(import.meta.dirname, 'src/components'),
    },
  },

  define: {
    __VUE_OPTIONS_API__: false, // Disable Options API for better tree shaking
  },

  build: {
    target: 'esnext',
  },

  server: {
    host: '127.0.0.1',
    port: 3000,
  },
})
