import { svelte } from '@sveltejs/vite-plugin-svelte';
import { createHash } from 'node:crypto';
import { defineConfig } from 'vitest/config';
import type { Plugin } from 'vite';

/**
 * Writes sw.js next to the build output. The files that the app needs to start are stored when the page is
 * first opened, so it starts without a network afterwards. The pictures of the guide and of the front page are
 * stored a little later, one by one, and a failure there does not stop the app from being kept.
 *
 * A new version waits until the person chooses to reload, so a page that is open keeps the files it started with.
 */
const OPTIONAL = /^\/assets\/(fig|hero)-/;

function offline(): Plugin {
  return {
    name: 'hopwise-offline',
    apply: 'build',
    generateBundle(_options, bundle) {
      const files = Object.keys(bundle).filter((name) => name !== 'sw.js');
      const urls = ['/', ...files.map((name) => `/${name}`), '/favicon.svg'];
      const version = createHash('sha256').update(urls.join('\n')).digest('hex').slice(0, 12);
      const core = urls.filter((url) => !OPTIONAL.test(url));
      const later = urls.filter((url) => OPTIONAL.test(url));
      const source = `const CACHE = 'hopwise-${version}';
const CORE = ${JSON.stringify(core)};
const LATER = ${JSON.stringify(later)};

self.addEventListener('install', (event) => {
  event.waitUntil(caches.open(CACHE).then((cache) => cache.addAll(CORE)));
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((keys) => Promise.all(keys.filter((key) => key !== CACHE).map((key) => caches.delete(key))))
      .then(() => self.clients.claim()),
  );
});

self.addEventListener('message', (event) => {
  if (event.data === 'skip') {
    self.skipWaiting();
  } else if (event.data === 'warm') {
    event.waitUntil(
      caches.open(CACHE).then(async (cache) => {
        for (const url of LATER) {
          try {
            if (!(await cache.match(url))) await cache.add(url);
          } catch {
            // The file is fetched and stored when a page asks for it.
          }
        }
      }),
    );
  }
});

self.addEventListener('fetch', (event) => {
  if (event.request.method !== 'GET') return;
  const url = new URL(event.request.url);
  if (url.origin !== self.location.origin) return;
  event.respondWith(
    caches.match(event.request, { ignoreSearch: true, ignoreVary: true }).then((hit) => {
      if (hit) return hit;
      if (event.request.mode === 'navigate') return caches.match('/');
      return fetch(event.request).then((response) => {
        if (response.ok && url.pathname.startsWith('/assets/')) {
          const copy = response.clone();
          caches.open(CACHE).then((cache) => cache.put(event.request, copy));
        }
        return response;
      });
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
