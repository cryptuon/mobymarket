import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'
import tailwindcss from '@tailwindcss/vite'
import { resolve } from 'path'

export default defineConfig({
  plugins: [vue(), tailwindcss()],

  resolve: {
    alias: {
      '@': resolve(import.meta.dirname, 'src'),
      '@components': resolve(import.meta.dirname, 'src/components'),
      '@composables': resolve(import.meta.dirname, 'src/composables'),
      '@stores': resolve(import.meta.dirname, 'src/stores'),
      '@utils': resolve(import.meta.dirname, 'src/utils'),
      '@types': resolve(import.meta.dirname, 'src/types'),
      '@assets': resolve(import.meta.dirname, 'src/assets'),
      '@views': resolve(import.meta.dirname, 'src/views'),
    },
  },

  define: {
    __VUE_OPTIONS_API__: false, // Disable Options API for better tree shaking
  },

  build: {
    target: 'esnext',
    rollupOptions: {
      output: {
        codeSplitting: {
          groups: [
            { name: 'vendor', test: /node_modules[\\/](vue|vue-router|pinia)[\\/]/ },
            { name: 'web3', test: /node_modules[\\/](viem|@wagmi[\\/]vue)[\\/]/ },
            { name: 'ui', test: /node_modules[\\/]@(headlessui|heroicons)[\\/]vue[\\/]/ },
            { name: 'utils', test: /node_modules[\\/](date-fns|decimal\.js|zod)[\\/]/ },
          ],
        },
      },
    },
  },

  server: {
    host: true,
    port: 3000,
    proxy: {
      '/api': {
        target: 'http://localhost:8080',
        changeOrigin: true,
      },
      '/ws': {
        target: 'ws://localhost:8080',
        ws: true,
      },
    },
  },

  optimizeDeps: {
    include: [
      'vue',
      'vue-router',
      'pinia',
      '@vueuse/core',
      'viem',
      'socket.io-client',
    ],
  },
})