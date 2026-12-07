import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { resolve } from 'node:path';

export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: {
    target: 'chrome120',
    rollupOptions: {
      input: {
        overlay: resolve(import.meta.dirname, 'overlay.html'),
        editor: resolve(import.meta.dirname, 'editor.html'),
      },
    },
  },
});
