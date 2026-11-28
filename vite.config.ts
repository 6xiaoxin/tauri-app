import { fileURLToPath, URL } from 'node:url'

import tailwindcss from '@tailwindcss/vite'
import vue from '@vitejs/plugin-vue'
import AutoImport from 'unplugin-auto-import/vite'
import Components from 'unplugin-vue-components/vite'
import { NaiveUiResolver } from 'unplugin-vue-components/resolvers'
import { defineConfig } from 'vite'

import { vitePluginObfuscate } from './build/vite-plugin-obfuscate'

const tauriDevHost = process.env['TAURI_DEV_HOST']
const disableObfuscate = process.env['VITE_DISABLE_OBFUSCATE'] === 'true'
const obfuscateVendor = process.env['VITE_OBFUSCATE_ALL'] === 'true'
const isCi = process.env['CI'] === 'true'

if (isCi && disableObfuscate) {
  throw new Error('VITE_DISABLE_OBFUSCATE cannot be enabled in CI builds')
}

export default defineConfig({
  plugins: [
    vue(),
    AutoImport({
      dts: false,
      imports: [
        {
          'naive-ui': ['useDialog', 'useLoadingBar', 'useMessage', 'useNotification'],
        },
      ],
    }),
    Components({
      dts: false,
      resolvers: [NaiveUiResolver()],
    }),
    tailwindcss(),
    vitePluginObfuscate({
      disabled: disableObfuscate,
      obfuscateVendor,
    }),
  ],
  resolve: {
    alias: {
      '@': fileURLToPath(new URL('./src', import.meta.url)),
    },
  },
  build: {
    sourcemap: false,
    minify: 'terser',
    terserOptions: {
      compress: {
        drop_console: true,
        drop_debugger: true,
        passes: 2,
      },
      format: {
        comments: false,
      },
      mangle: true,
    },
    rolldownOptions: {
      output: {
        comments: false,
        codeSplitting: {
          groups: [
            {
              name: 'vendor',
              test: /node_modules/,
            },
          ],
        },
      },
    },
  },
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: tauriDevHost ?? false,
    hmr:
      tauriDevHost === undefined
        ? undefined
        : {
            protocol: 'ws',
            host: tauriDevHost,
            port: 1421,
          },
    watch: {
      ignored: ['**/src-tauri/**'],
    },
  },
})
