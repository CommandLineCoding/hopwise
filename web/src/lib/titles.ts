import { chapters, guideParts } from './guide';
import { findLab } from './library';
import type { Route } from './router.svelte';

const SITE = 'Hopwise';

/**
 * The title of the tab, which a screen reader reads first on every page and the browser lists in its history.
 * It names the page, then the site, such as "Two routers with RIP - Hopwise".
 */
export function pageTitle(route: Route, state: { labName: string; inWorkspace: boolean }): string {
  const named = (name: string) => `${name} - ${SITE}`;
  switch (route.name) {
    case 'landing':
      return `${SITE}: a network lab in your browser`;
    case 'project':
      return named('About');
    case 'changes':
      return named('Changes');
    case 'privacy':
      return named('Privacy');
    case 'contribute':
      return named('Contribute');
    case 'guide': {
      if (route.chapter === null) return named('Guide');
      const chapter = chapters.find((c) => c.n === route.chapter);
      const part = guideParts.find((p) => p.chapter === route.chapter && p.slug === route.part);
      const what = chapter ? `Chapter ${chapter.n}, ${chapter.title}` : 'Guide';
      return named(part && part.slug !== guideParts.find((p) => p.chapter === route.chapter)?.slug ? `${part.title}, ${what}` : what);
    }
    case 'library':
      return named(route.tab === 'community' ? 'Community labs' : 'Lab library');
    case 'lab':
      return named(findLab(route.id)?.title ?? 'Lab library');
    case 'notfound':
      return named('Page not found');
    case 'app':
      return state.inWorkspace ? named(state.labName || 'Lab') : named('Labs');
  }
}
