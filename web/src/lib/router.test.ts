import { describe, expect, it } from 'vitest';
import { match } from './router.svelte';

describe('routes', () => {
  it('keeps the app at the front page', () => {
    expect(match('/')).toEqual({ name: 'app' });
    expect(match('/index.html')).toEqual({ name: 'app' });
  });

  it('knows the information pages', () => {
    expect(match('/about')).toEqual({ name: 'landing' });
    expect(match('/about/project')).toEqual({ name: 'project' });
    expect(match('/about/changes')).toEqual({ name: 'changes' });
    expect(match('/about/privacy')).toEqual({ name: 'privacy' });
    expect(match('/about/contribute')).toEqual({ name: 'contribute' });
  });

  it('reads guide chapters from 1 to 5 only', () => {
    expect(match('/guide')).toEqual({ name: 'guide', chapter: null });
    expect(match('/guide/3')).toEqual({ name: 'guide', chapter: 3 });
    expect(match('/guide/6')).toEqual({ name: 'notfound' });
    expect(match('/guide/0')).toEqual({ name: 'notfound' });
  });

  it('reads the library routes', () => {
    expect(match('/library')).toEqual({ name: 'library', tab: 'prebuilt' });
    expect(match('/library/community')).toEqual({ name: 'library', tab: 'community' });
    expect(match('/library/share')).toEqual({ name: 'library', tab: 'community', share: true });
    expect(match('/library/two-routers-with-rip')).toEqual({ name: 'lab', id: 'two-routers-with-rip' });
  });

  it('ignores a trailing slash and refuses anything else', () => {
    expect(match('/guide/')).toEqual({ name: 'guide', chapter: null });
    expect(match('/library/Not Valid')).toEqual({ name: 'notfound' });
    expect(match('/nope')).toEqual({ name: 'notfound' });
  });
});

describe('the parts of chapter 3', () => {
  it('have their own addresses, and the old one still works', () => {
    expect(match('/guide/3')).toEqual({ name: 'guide', chapter: 3 });
    expect(match('/guide/3/protocols')).toEqual({ name: 'guide', chapter: 3, part: 'protocols' });
    expect(match('/guide/3/physical')).toEqual({ name: 'guide', chapter: 3, part: 'physical' });
    expect(match('/guide/3/nonsense')).toEqual({ name: 'notfound' });
    expect(match('/guide/2/protocols')).toEqual({ name: 'notfound' });
  });
});
