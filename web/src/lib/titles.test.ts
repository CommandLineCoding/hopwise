import { beforeEach, describe, expect, it } from 'vitest';
import { focusHeading } from './focus';
import { match } from './router.svelte';
import { pageTitle } from './titles';

const none = { labName: '', inWorkspace: false };

describe('page titles', () => {
  it('name the page and then the site', () => {
    expect(pageTitle(match('/library'), none)).toBe('Lab library - Hopwise');
    expect(pageTitle(match('/library/community'), none)).toBe('Community labs - Hopwise');
    expect(pageTitle(match('/about/changes'), none)).toBe('Changes - Hopwise');
    expect(pageTitle(match('/nonsense'), none)).toBe('Page not found - Hopwise');
  });

  it('name the lab on a lab page', () => {
    expect(pageTitle(match('/library/two-routers-with-rip'), none)).toBe('Two routers with RIP - Hopwise');
  });

  it('name the lab in the workspace, and the start page when none is open', () => {
    expect(pageTitle(match('/'), { labName: 'two-routers-with-rip', inWorkspace: true })).toBe('two-routers-with-rip - Hopwise');
    expect(pageTitle(match('/'), none)).toBe('Labs - Hopwise');
  });

  it('name the chapter and the part of the guide', () => {
    expect(pageTitle(match('/guide'), none)).toBe('Guide - Hopwise');
    expect(pageTitle(match('/guide/2'), none)).toBe('Chapter 2, Building a topology - Hopwise');
    expect(pageTitle(match('/guide/3'), none)).toBe('Chapter 3, Configuring devices - Hopwise');
    expect(pageTitle(match('/guide/3/protocols'), none)).toBe('Protocols, Chapter 3, Configuring devices - Hopwise');
  });

  it('are not the same on two pages', () => {
    const titles = ['/about', '/about/project', '/about/changes', '/about/privacy', '/about/contribute', '/guide', '/library', '/library/community'].map((p) => pageTitle(match(p), none));
    expect(new Set(titles).size).toBe(titles.length);
  });
});

describe('the heading that gets the focus', () => {
  beforeEach(() => {
    document.body.innerHTML = '';
  });

  it('is the main heading, and it can be focused without being in the tab order', () => {
    document.body.innerHTML = '<header><h1>Site</h1></header><main><h1 id="main">Lab library</h1></main>';
    expect(focusHeading()).toBe(true);
    expect(document.activeElement?.id).toBe('main');
    expect(document.activeElement?.getAttribute('tabindex')).toBe('-1');
  });

  it('says so when the page has no heading', () => {
    document.body.innerHTML = '<main><p>No heading</p></main>';
    expect(focusHeading()).toBe(false);
  });
});
