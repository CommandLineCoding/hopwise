/** A small router for the pages around the app. The app itself stays at / and keeps its own state. */

export type Route =
  | { name: 'app' }
  | { name: 'landing' }
  | { name: 'project' }
  | { name: 'changes' }
  | { name: 'privacy' }
  | { name: 'contribute' }
  | { name: 'guide'; chapter: number | null; part?: string }
  | { name: 'library'; tab: 'prebuilt' | 'community'; share?: boolean }
  | { name: 'lab'; id: string }
  | { name: 'notfound' };

export function match(path: string): Route {
  const p = path.replace(/\/+$/, '') || '/';
  if (p === '/' || p === '/index.html') return { name: 'app' };
  if (p === '/about') return { name: 'landing' };
  if (p === '/about/project') return { name: 'project' };
  if (p === '/about/changes') return { name: 'changes' };
  if (p === '/about/privacy') return { name: 'privacy' };
  if (p === '/about/contribute') return { name: 'contribute' };
  if (p === '/guide') return { name: 'guide', chapter: null };
  const chapter = /^\/guide\/([1-5])$/.exec(p);
  if (chapter) return { name: 'guide', chapter: Number(chapter[1]) };
  const part = /^\/guide\/3\/(devices|protocols|physical)$/.exec(p);
  if (part) return { name: 'guide', chapter: 3, part: part[1] };
  if (p === '/library') return { name: 'library', tab: 'prebuilt' };
  if (p === '/library/community') return { name: 'library', tab: 'community' };
  if (p === '/library/share') return { name: 'library', tab: 'community', share: true };
  const lab = /^\/library\/([a-z0-9-]+)$/.exec(p);
  if (lab) return { name: 'lab', id: lab[1] };
  return { name: 'notfound' };
}

class Router {
  path = $state(location.pathname);
  route = $derived(match(this.path));

  constructor() {
    window.addEventListener('popstate', () => {
      this.path = location.pathname;
    });
  }

  go(path: string, options: { replace?: boolean } = {}) {
    const url = new URL(path, location.origin);
    if (url.pathname !== location.pathname || url.search !== location.search) {
      if (options.replace) history.replaceState(null, '', url.pathname + url.search + url.hash);
      else history.pushState(null, '', url.pathname + url.search + url.hash);
    }
    this.path = url.pathname;
    window.scrollTo(0, 0);
    const id = url.hash.slice(1);
    if (id) requestAnimationFrame(() => document.getElementById(id)?.scrollIntoView());
  }
}

export const router = new Router();

/** Svelte attachment for links: normal clicks move within the app, and the rest (new tab, copy) work as usual. */
export function link(node: HTMLAnchorElement) {
  const onClick = (event: MouseEvent) => {
    if (event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
    const href = node.getAttribute('href');
    if (!href || !href.startsWith('/') || node.target === '_blank') return;
    event.preventDefault();
    router.go(href);
  };
  node.addEventListener('click', onClick);
  return () => node.removeEventListener('click', onClick);
}
