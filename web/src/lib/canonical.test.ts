import { describe, expect, it } from 'vitest';
import { canonicalUrl, setCanonical } from './canonical';

describe('the address of a page for search engines', () => {
  it('has no query, no fragment and no slash at the end', () => {
    expect(canonicalUrl('/library/first-ping-and-arp/')).toBe('https://hopwise.commandlinecoding.in/library/first-ping-and-arp');
    expect(canonicalUrl('/#lab=abc')).toBe('https://hopwise.commandlinecoding.in/');
    expect(canonicalUrl('/guide/3?x=1')).toBe('https://hopwise.commandlinecoding.in/guide/3');
  });

  it('is the site itself for the front page, with or without index.html', () => {
    expect(canonicalUrl('/')).toBe('https://hopwise.commandlinecoding.in/');
    expect(canonicalUrl('/index.html')).toBe('https://hopwise.commandlinecoding.in/');
  });

  it('is written to the link and to the shared address', () => {
    document.head.innerHTML = '<link rel="canonical" href="x"><meta property="og:url" content="x">';
    setCanonical('/about/privacy');
    expect(document.querySelector('link[rel="canonical"]')!.getAttribute('href')).toBe('https://hopwise.commandlinecoding.in/about/privacy');
    expect(document.querySelector('meta[property="og:url"]')!.getAttribute('content')).toBe('https://hopwise.commandlinecoding.in/about/privacy');
  });
});
