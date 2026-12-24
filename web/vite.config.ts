import { svelte } from '@sveltejs/vite-plugin-svelte';
import { createHash } from 'node:crypto';
import { defineConfig } from 'vitest/config';
import type { Plugin } from 'vite';

/**
 * Writes sw.js next to the build output. It stores every built file when the
 * page is first opened, so the app starts without a network afterwards.
 */
function offline(): Plugin {
  return {
    name: 'hopwise-offline',
    apply: 'build',
    generateBundle(_options, bundle) {
      const files = Object.keys(bundle).filter((name) => name !== 'sw.js');
      const urls = ['/', ...files.map((name) => `/${name}`), '/favicon.svg'];
      const version = createHash('sha256').update(urls.join('\n')).digest('hex').slice(0, 12);
      const source = `const CACHE = 'hopwise-${version}';
const FILES = ${JSON.stringify(urls)};

self.addEventListener('install', (event) => {
  event.waitUntil(
    caches.open(CACHE).then((cache) => cache.addAll(FILES)).then(() => self.skipWaiting()),
  );
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((keys) => Promise.all(keys.filter((key) => key !== CACHE).map((key) => caches.delete(key))))
      .then(() => self.clients.claim()),
  );
});

self.addEventListener('fetch', (event) => {
  if (event.request.method !== 'GET') return;
  const url = new URL(event.request.url);
  if (url.origin !== self.location.origin) return;
  event.respondWith(
    caches.match(event.request, { ignoreSearch: true, ignoreVary: true }).then((hit) => {
      if (hit) return hit;
      if (event.request.mode === 'navigate') return caches.match('/');
      return fetch(event.request);
    }),
  );
});
`;
      this.emitFile({ type: 'asset', fileName: 'sw.js', source });
    },
  };
}

export default defineConfig({
  plugins: [svelte(), offline()],
  worker: { format: 'es' },
  // The example labs live in ../labs, outside this folder.
  server: { fs: { allow: ['..'] } },
  build: { target: 'es2022', sourcemap: false },
  // Tests mount components in jsdom, so Svelte has to load its browser build and not the server one.
  resolve: process.env.VITEST ? { conditions: ['browser'] } : undefined,
  test: {
    environment: 'jsdom',
    include: ['src/**/*.test.ts'],
  },
});
