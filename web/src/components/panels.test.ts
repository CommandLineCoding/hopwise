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
