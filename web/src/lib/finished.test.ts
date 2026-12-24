import { beforeEach, describe, expect, it } from 'vitest';
import { isFinished, markFinished } from './finished';
import { LEVELS, effortLabel, prebuilt } from './library';

beforeEach(() => localStorage.clear());

describe('labs that were finished', () => {
  it('are remembered, once', () => {
    expect(isFinished('your-first-ping')).toBe(false);
    markFinished('your-first-ping');
    markFinished('your-first-ping');
    expect(isFinished('your-first-ping')).toBe(true);
    expect(JSON.parse(localStorage.getItem('hopwise:finished')!)).toEqual(['your-first-ping']);
  });

  it('survive damaged storage', () => {
    localStorage.setItem('hopwise:finished', '{oops');
    expect(isFinished('x')).toBe(false);
    markFinished('x');
    expect(isFinished('x')).toBe(true);
  });
});

describe('the order of the library', () => {
  it('starts with Your first ping', () => {
    expect(prebuilt[0].id).toBe('your-first-ping');
  });

  it('puts the easiest lab of each unit first', () => {
    for (let unit = 1; unit <= 5; unit++) {
      const labs = prebuilt.filter((l) => l.unit === unit);
      const levels = labs.map((l) => LEVELS.indexOf(l.level!));
      expect([...levels].sort((a, b) => a - b), `unit ${unit}`).toEqual(levels);
    }
  });

  it('gives every lab a level and a time', () => {
    for (const lab of prebuilt) {
      expect(lab.level, lab.id).toBeTruthy();
      expect(lab.minutes, lab.id).toBeGreaterThan(0);
    }
    expect(effortLabel({ level: 'easy', minutes: 10 })).toBe('Easy, about 10 minutes');
  });

  it('keeps the units in order', () => {
    const units = prebuilt.map((l) => l.unit);
    expect([...units].sort((a, b) => a - b)).toEqual(units);
  });
});
