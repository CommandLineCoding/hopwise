import { describe, expect, it } from 'vitest';
import { chapters, guideAddress, guideParts, searchGuide, sectionsOnPage } from './guide';

describe('guide', () => {
  it('has five chapters numbered in order, each with sections and a summary', () => {
    expect(chapters.map((c) => c.n)).toEqual([1, 2, 3, 4, 5]);
    for (const c of chapters) {
      expect(c.sections.length).toBeGreaterThan(0);
      expect(c.summary.length).toBeGreaterThan(0);
      c.sections.forEach((s, i) => expect(s.num).toBe(`${c.n}.${i + 1}`));
    }
  });

  it('gives every figure a description and a label', () => {
    for (const c of chapters)
      for (const s of c.sections)
        for (const b of s.blocks)
          if (b.t === 'figure') {
            expect(b.alt.length).toBeGreaterThan(10);
            expect(b.label).toMatch(/^Figure \d\.\d$/);
          }
  });

  it('finds sections that contain every word', () => {
    const hits = searchGuide('arp cache');
    expect(hits.length).toBeGreaterThan(0);
    expect(hits.every((h) => h.title.length > 0 && h.chapter >= 1)).toBe(true);
    expect(searchGuide('zzzzzz')).toEqual([]);
    expect(searchGuide('   ')).toEqual([]);
  });

  it('finds the share link section from a plain question', () => {
    expect(searchGuide('share link').some((h) => h.section === '5.2')).toBe(true);
  });
});

describe('the parts of chapter 3', () => {
  const three = chapters.find((c) => c.n === 3)!;

  it('cover every section once, in order', () => {
    const seen = guideParts.flatMap((p) => sectionsOnPage(three, p.slug).map((s) => s.id));
    expect(seen).toEqual(three.sections.map((s) => s.id));
    expect(new Set(seen).size).toBe(three.sections.length);
  });

  it('keep the section numbers', () => {
    expect(sectionsOnPage(three, 'protocols').map((s) => s.id)).toContain('3.17');
    expect(sectionsOnPage(three, 'devices').map((s) => s.id)).not.toContain('3.17');
    expect(sectionsOnPage(three, 'physical').map((s) => s.id)).toEqual(['3.19', '3.20']);
  });

  it('are shorter than the chapter was', () => {
    for (const p of guideParts) expect(sectionsOnPage(three, p.slug).length).toBeLessThan(three.sections.length);
  });

  it('send an old address to the page that has the section', () => {
    expect(guideAddress(3, '3.17')).toBe('/guide/3/protocols#s3.17');
    expect(guideAddress(3, '3.2')).toBe('/guide/3#s3.2');
    expect(guideAddress(3, '3.20')).toBe('/guide/3/physical#s3.20');
    expect(guideAddress(2, '2.1')).toBe('/guide/2#s2.1');
    expect(guideAddress(3)).toBe('/guide/3');
  });

  it('give a page without a part the first part', () => {
    expect(sectionsOnPage(three).map((s) => s.id)).toEqual(sectionsOnPage(three, 'devices').map((s) => s.id));
  });

  it('leave a chapter of one page alone', () => {
    const two = chapters.find((c) => c.n === 2)!;
    expect(sectionsOnPage(two)).toEqual(two.sections);
  });
});
