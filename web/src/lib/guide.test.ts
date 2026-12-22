import { describe, expect, it } from 'vitest';
import { chapters, searchGuide } from './guide';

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
