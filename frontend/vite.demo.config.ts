import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'
import tailwind from 'tailwindcss'
import { resolve } from 'path'

export default defineConfig({
  plugins: [vue()],
  css: {
    postcss: {
      plugins: [
        tailwind({ content: ['./src/demo/*.vue', './src/components/{analytics/cards,ui}/**/*.vue'] }),
      ],
    },
  },

  resolve: {
    alias: {
      '@components': resolve(__dirname, 'src/components'),
    },
  },

  define: {
    __VUE_OPTIONS_API__: false, // Disable Options API for better tree shaking
  },

  build: {
    target: 'esnext',
    minify: 'esbuild',
  },

  server: {
    host: '127.0.0.1',
    port: 3000,
  },
})
