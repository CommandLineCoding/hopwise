import { describe, expect, it } from 'vitest';
import { changes, longDate } from './changes';

describe('the list of changes', () => {
  it('has the newest entry first, with real dates', () => {
    const dates = changes.map((c) => c.date);
    for (const d of dates) expect(d).toMatch(/^\d{4}-\d{2}-\d{2}$/);
    expect([...dates].sort().reverse()).toEqual(dates);
    expect(new Set(dates).size).toBe(dates.length);
  });

  it('has a title and at least one line for every entry', () => {
    for (const c of changes) {
      expect(c.title.length).toBeGreaterThan(0);
      expect(c.items.length).toBeGreaterThan(0);
    }
  });

  it('uses plain punctuation', () => {
    const text = changes.flatMap((c) => [c.title, ...c.items]).join(' ');
    expect(text).not.toMatch(/[—–‘’“”]/);
  });

  it('writes a date in words', () => {
    expect(longDate('2026-12-25')).toBe('25 December 2026');
    expect(longDate('2027-01-03')).toBe('3 January 2027');
  });
});
