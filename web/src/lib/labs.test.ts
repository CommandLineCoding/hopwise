import { describe, expect, it } from 'vitest';
import { parse } from './labfile';
import { parseCommunityToml, prebuilt, labFor } from './library';

const files = import.meta.glob('../../../labs/**/*.clc', { query: '?raw', import: 'default', eager: true }) as Record<string, string>;
const tomls = import.meta.glob('../../../labs/community/labs.toml', { query: '?raw', import: 'default', eager: true }) as Record<string, string>;

describe('lab files', () => {
  it('finds the shipped labs', () => {
    expect(Object.keys(files).length).toBeGreaterThan(0);
  });

  it.each(Object.entries(files))('%s opens', (_path, text) => {
    const result = parse(text);
    expect(result.ok, result.ok ? '' : `${result.title}: ${result.detail}`).toBe(true);
  });
});

describe('pre-built catalog', () => {
  it('has a lab file for every lab that is marked as openable, and none for the rest', () => {
    for (const lab of prebuilt) {
      if (lab.file) expect(labFor(lab), `${lab.id} points at a missing or damaged file`).not.toBeNull();
      else expect(lab.needs, `${lab.id} has no file and no reason`).toBeTruthy();
    }
  });

  it('counts devices correctly for the labs that open', () => {
    for (const lab of prebuilt) {
      const data = labFor(lab);
      if (data) expect(data.devices.length, `${lab.id} lists the wrong device count`).toBe(lab.devices);
    }
  });

  it('has unique ids and a unit from 1 to 5', () => {
    expect(new Set(prebuilt.map((l) => l.id)).size).toBe(prebuilt.length);
    for (const lab of prebuilt) expect(lab.unit >= 1 && lab.unit <= 5).toBe(true);
  });
});

describe('community labs', () => {
  const list = parseCommunityToml(Object.values(tomls)[0] ?? '');
  const community = Object.keys(files)
    .filter((p) => p.includes('/labs/community/'))
    .map((p) => p.split('/').pop() as string);

  it('has every field on every entry', () => {
    for (const entry of list) {
      for (const key of ['file', 'title', 'author', 'unit']) expect(entry[key], `${entry.file ?? '?'} is missing ${key}`).toBeTruthy();
      expect(entry.title.length, `${entry.file} title is too long`).toBeLessThanOrEqual(60);
      expect((entry.summary ?? '').length, `${entry.file} summary is too long`).toBeLessThanOrEqual(200);
      const unit = Number(entry.unit);
      expect(unit >= 1 && unit <= 5, `${entry.file} unit must be a number from 1 to 5`).toBe(true);
      expect(entry.file.endsWith('.clc'), `${entry.file} must end in .clc`).toBe(true);
    }
  });

  it('has a file for every entry and an entry for every file', () => {
    const listed = list.map((e) => e.file);
    for (const file of listed) expect(community, `${file} is listed but not in the folder`).toContain(file);
    for (const file of community) expect(listed, `${file} has no entry in labs.toml`).toContain(file);
    expect(new Set(listed).size, 'a file is listed twice').toBe(listed.length);
  });

  it('reads both text and number values', () => {
    const parsed = parseCommunityToml('[[lab]]\nfile = "a.clc"\nunit = 3\n[[lab]]\nfile = "b.clc"\nunit = 2\n');
    expect(parsed).toEqual([{ file: 'a.clc', unit: '3' }, { file: 'b.clc', unit: '2' }]);
  });
});
