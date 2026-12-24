// Fails when the build is larger than the limits below. Run it after `pnpm build`.
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { gzipSync } from 'node:zlib';
import { join } from 'node:path';

const dist = new URL('../dist/', import.meta.url).pathname;
const assets = join(dist, 'assets');
const KB = 1024;

// Sizes are what a browser downloads: gzip for text and for the engine, the file itself for pictures and fonts.
const limits = [
  { name: 'the first script (every page)', match: /^index-.*\.js$/, gzip: 170 * KB },
  { name: 'the workspace script', match: /^Workspace-.*\.js$/, gzip: 270 * KB },
  { name: 'the engine (WebAssembly)', match: /\.wasm$/, gzip: 420 * KB },
  { name: 'the first stylesheet', match: /^index-.*\.css$/, gzip: 12 * KB },
];
const TOTAL = 3.4 * 1024 * KB;

const files = readdirSync(assets);
let failed = false;
const line = (ok, text) => {
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${text}`);
  if (!ok) failed = true;
};

for (const limit of limits) {
  const found = files.filter((f) => limit.match.test(f));
  if (found.length === 0) line(false, `${limit.name}: no file found`);
  for (const f of found) {
    const size = gzipSync(readFileSync(join(assets, f))).length;
    line(size <= limit.gzip, `${limit.name}, ${f}: ${(size / KB).toFixed(1)} KB gzip, limit ${(limit.gzip / KB).toFixed(0)} KB`);
  }
}

const fonts = files.filter((f) => /\.woff2?$/.test(f));
line(fonts.every((f) => /latin/.test(f)) && fonts.length <= 3, `fonts: ${fonts.length} files, Latin only`);

const total = [...files.map((f) => join(assets, f)), join(dist, 'index.html'), join(dist, 'sw.js')].reduce((sum, f) => sum + statSync(f).size, 0);
line(total <= TOTAL, `everything stored for offline use: ${(total / KB / KB).toFixed(2)} MB, limit ${(TOTAL / KB / KB).toFixed(1)} MB`);

process.exit(failed ? 1 : 0);
