import { svelte } from '@sveltejs/vite-plugin-svelte';
import { createHash } from 'node:crypto';
import { execSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { defineConfig } from 'vitest/config';
import type { Plugin } from 'vite';

/**
 * Writes sw.js next to the build output. The files that the app needs to start are stored when the page is
 * first opened, so it starts without a network afterwards. The pictures of the guide and of the front page are
 * stored a little later, one by one, and a failure there does not stop the app from being kept.
 *
 * A new version waits until the person chooses to reload, so a page that is open keeps the files it started with.
 */
const SITE = 'https://hopwise.commandlinecoding.in'; // The same address is in lib/canonical.ts.

/** The version from package.json and the commit that was built, shown in the footer of the information pages. */
function buildInfo() {
  const version = (JSON.parse(readFileSync(new URL('./package.json', import.meta.url), 'utf8')) as { version: string }).version;
  let commit = process.env.GITHUB_SHA?.slice(0, 7) ?? '';
  if (!commit) {
    try {
      commit = execSync('git rev-parse --short=7 HEAD', { stdio: ['ignore', 'pipe', 'ignore'] }).toString().trim();
    } catch {
      commit = '';
    }
  }
  return { version, commit };
}

/** Writes sitemap.xml with the pages that a search engine can open, and one page for each lab in the library. */
function sitemap(): Plugin {
  return {
    name: 'hopwise-sitemap',
    apply: 'build',
    generateBundle() {
      // A lab page is named by the id in the catalog, which is not always the name of the file.
      const catalog = readFileSync(new URL('./src/lib/library-catalog.ts', import.meta.url), 'utf8');
      const labs = [...catalog.matchAll(/^\s{4}id: '([a-z0-9-]+)'/gm)].map((m) => `/library/${m[1]}`);
      const pages = ['/', '/about', '/about/project', '/about/changes', '/about/contribute', '/about/privacy', '/guide', '/library', ...labs];
      const body = pages.map((path) => `  <url><loc>${SITE}${path === '/' ? '/' : path}</loc></url>`).join('\n');
      this.emitFile({ type: 'asset', fileName: 'sitemap.xml', source: `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${body}\n</urlset>\n` });
    },
  };
}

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
  plugins: [svelte(), offline(), sitemap()],
  define: {
    __APP_VERSION__: JSON.stringify(buildInfo().version),
    __APP_COMMIT__: JSON.stringify(buildInfo().commit),
  },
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
