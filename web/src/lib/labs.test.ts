import { describe, expect, it } from 'vitest';
import { parse } from './labfile';

const files = import.meta.glob('../../../labs/**/*.clc', { query: '?raw', import: 'default', eager: true }) as Record<string, string>;
const tomls = import.meta.glob('../../../labs/community/labs.toml', { query: '?raw', import: 'default', eager: true }) as Record<string, string>;

const REQUIRED = ['file', 'title', 'author', 'unit', 'summary'] as const;
const LIMITS: Record<string, number> = { title: 60, summary: 200 };

/** Reads the [[lab]] blocks of labs.toml. It handles only the simple key = "value" lines that file uses. */
function entries(text: string): Record<string, string>[] {
  const blocks: Record<string, string>[] = [];
  for (const line of text.split('\n')) {
    const trimmed = line.trim();
    if (trimmed === '[[lab]]') blocks.push({});
    else {
      const match = /^(\w+)\s*=\s*"(.*)"$/.exec(trimmed);
      if (match && blocks.length > 0) blocks[blocks.length - 1][match[1]] = match[2];
    }
  }
  return blocks;
}

describe('lab files', () => {
  it('finds the shipped labs', () => {
    expect(Object.keys(files).length).toBeGreaterThan(0);
  });

  it.each(Object.entries(files))('%s opens', (_path, text) => {
    const result = parse(text);
    expect(result.ok, result.ok ? '' : `${result.title}: ${result.detail}`).toBe(true);
  });
});

describe('community labs', () => {
  const list = entries(Object.values(tomls)[0] ?? '');
  const community = Object.keys(files)
    .filter((p) => p.includes('/labs/community/'))
    .map((p) => p.split('/').pop() as string);

  it('has every field on every entry', () => {
    for (const entry of list) {
      for (const key of REQUIRED) expect(entry[key], `${entry.file ?? '?'} is missing ${key}`).toBeTruthy();
      for (const [key, max] of Object.entries(LIMITS)) expect(entry[key].length, `${entry.file} ${key} is too long`).toBeLessThanOrEqual(max);
      expect(entry.file.endsWith('.clc'), `${entry.file} must end in .clc`).toBe(true);
    }
  });

  it('has a file for every entry and an entry for every file', () => {
    const listed = list.map((e) => e.file);
    for (const file of listed) expect(community, `${file} is listed but not in the folder`).toContain(file);
    for (const file of community) expect(listed, `${file} has no entry in labs.toml`).toContain(file);
    expect(new Set(listed).size, 'a file is listed twice').toBe(listed.length);
  });
});
