import { cpSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import vue from '@vitejs/plugin-vue'
import tailwind from 'tailwindcss'

const path = (relative) => fileURLToPath(new URL(relative, import.meta.url))

// Keep component resolution in this package, independent of the parent tsconfig and wallet dependencies.
const components = path('.generated/components')
for (const dir of ['analytics/cards', 'ui']) {
  cpSync(path('../../frontend/src/components/' + dir), components + '/' + dir, { recursive: true })
}

export default {
  plugins: [vue()],
  resolve: { alias: { '@components': components } },
  css: {
    postcss: {
      plugins: [tailwind({ content: ['./Dashboard.vue', './.generated/components/**/*.vue'] })],
    },
  },
}
