// Serves dist with the header rules of public/_headers, so the tests run under the same content security policy as the site.
import http from 'node:http';
import { existsSync, readFileSync, statSync } from 'node:fs';
import { extname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const dist = fileURLToPath(new URL('../dist', import.meta.url));
const everyPage = {};
let inEveryPage = false;
for (const line of readFileSync(join(dist, '_headers'), 'utf8').split('\n')) {
  if (line.startsWith('/*')) inEveryPage = true;
  else if (/^\S/.test(line)) inEveryPage = false;
  const header = /^\s+([\w-]+): (.*)$/.exec(line);
  if (inEveryPage && header) everyPage[header[1]] = header[2];
}
const types = { '.js': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm', '.html': 'text/html', '.svg': 'image/svg+xml', '.webp': 'image/webp', '.woff2': 'font/woff2', '.png': 'image/png', '.xml': 'application/xml', '.txt': 'text/plain' };

http
  .createServer((req, res) => {
    const path = decodeURIComponent((req.url ?? '/').split('?')[0]);
    let file = join(dist, path);
    // Any other address is a page of the app, which the router draws.
    if (!file.startsWith(dist) || !existsSync(file) || statSync(file).isDirectory()) file = join(dist, 'index.html');
    res.writeHead(200, { ...everyPage, 'Content-Type': types[extname(file)] ?? 'application/octet-stream' });
    res.end(readFileSync(file));
  })
  .listen(4175, () => console.log('http://localhost:4175'));
