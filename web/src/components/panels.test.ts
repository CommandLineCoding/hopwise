import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

/** The text of one rule of a component's style block. */
function rule(file: string, selector: string): string {
  const css = readFileSync(new URL(file, import.meta.url), 'utf8').split('<style>')[1] ?? '';
  const found = [...css.matchAll(/([^{}]+)\{([^}]*)\}/g)].filter((m) => m[1].trim() === selector).map((m) => m[2]);
  return found.join('\n');
}

describe('the device panel', () => {
  // The panel is a column with a limited height. A row that scrolls sideways can shrink, and its text was cut off.
  it('keeps the tab row at its own height', () => {
    expect(rule('./DevicePanel.svelte', '.tabs')).toMatch(/flex-shrink:\s*0/);
  });

  it('keeps the header at its own height', () => {
    expect(rule('./DevicePanel.svelte', 'header')).toMatch(/flex-shrink:\s*0/);
  });

  it('lets only the body scroll', () => {
    expect(rule('./DevicePanel.svelte', '.body')).toMatch(/overflow:\s*auto/);
  });
});

describe('the panels above the bottom bar', () => {
  const file = './Workspace.svelte';
  const source = () => readFileSync(new URL(file, import.meta.url), 'utf8');

  // In a window about 1280 pixels wide the picker's icons wrap onto a second row, and the bar grew over the guide.
  it('take their room from the height the bottom bar really has', () => {
    expect(source()).toMatch(/class="bottom" bind:clientHeight=\{bottomHeight\}/);
    expect(source()).toMatch(/const dock = \$derived\(Math\.max\([^)]*bottomHeight \+ 16\)\)/);
  });

  it('let the bottom bar grow upwards with what it holds', () => {
    const bar = rule('./Workspace.svelte', '.bottom');
    expect(bar).toMatch(/min-height:\s*var\(--dock-h/);
    expect(bar).not.toMatch(/(^|[^-])height:\s*var\(--dock-h/);
  });
});
