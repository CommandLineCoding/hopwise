export const SITE = 'https://hopwise.commandlinecoding.in';

/** The address a search engine should list for a page: no query, no #, and no slash at the end except for the front page. */
export function canonicalUrl(path: string): string {
  const clean = path.split(/[?#]/)[0].replace(/\/+$/, '').replace(/\/index\.html$/, '');
  return `${SITE}${clean === '' ? '/' : clean}`;
}

/** Points the canonical link and the shared address of the page at `path`. */
export function setCanonical(path: string, doc: Document = document) {
  const url = canonicalUrl(path);
  doc.querySelector('link[rel="canonical"]')?.setAttribute('href', url);
  doc.querySelector('meta[property="og:url"]')?.setAttribute('content', url);
}
