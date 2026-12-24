import { hostAddressProblem } from './addrcheck';
import { baseName } from './kinds';
import { describe, expect, it } from 'vitest';
import { parse } from './labfile';
import { deviceCount, featuredLabs, parseCommunityToml, prebuilt, labFor } from './library';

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
  it('has a lab file that opens for every lab', () => {
    for (const lab of prebuilt) expect(labFor(lab), `${lab.id} points at a missing or damaged file`).not.toBeNull();
  });

  it('has the labs that the start page offers', () => {
    expect(featuredLabs().map((l) => l.id)).toEqual(['first-ping-and-arp', 'two-routers-with-rip', 'subnetting-practice', 'names-with-dns']);
  });

  it('counts devices correctly for the labs that open', () => {
    for (const lab of prebuilt) {
      const data = labFor(lab);
      if (data) expect(data.devices.length, `${lab.id} lists the wrong device count`).toBe(lab.devices);
    }
  });

  it('never says a lab that can be opened has no devices', () => {
    for (const lab of prebuilt) if (lab.file) expect(deviceCount(lab), `${lab.id} shows no devices`).not.toMatch(/^0 /);
    const first = prebuilt.find((l) => l.id === 'your-first-ping');
    expect(first && deviceCount(first)).toBe('3 devices to place');
  });

  it('has unique ids and a unit from 1 to 5', () => {
    expect(new Set(prebuilt.map((l) => l.id)).size).toBe(prebuilt.length);
    for (const lab of prebuilt) expect(lab.unit >= 1 && lab.unit <= 5).toBe(true);
  });
});

describe('addresses in the shipped labs', () => {
  it.each(Object.entries(files))('%s uses only addresses that a host can have', (_path, text) => {
    const result = parse(text);
    if (!result.ok) return;
    for (const d of result.lab.devices) {
      if (d.config?.ip && !d.config.dhcp) expect(hostAddressProblem(d.config.ip, d.config.mask), `${d.name}: ${d.config.ip}`).toBeNull();
      for (const [port, i] of Object.entries(d.router?.interfaces ?? {})) if (i.ip) expect(hostAddressProblem(i.ip, i.mask), `${d.name} ${port}: ${i.ip}`).toBeNull();
    }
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

describe('guided labs', () => {
  const guided = Object.entries(files).map(([path, text]) => ({ path, parsed: parse(text) })).filter((x) => x.parsed.ok && x.parsed.lab.guide);

  it('has guided steps for every pre-built lab', () => {
    const without = prebuilt.filter((l) => l.file && !labFor(l)?.guide).map((l) => l.id);
    expect(without).toEqual([]);
  });

  it('gives most steps a check, so the guide can tell when a step is done', () => {
    for (const g of guided) {
      const path = g.path;
      if (!g.parsed.ok) continue;
      const steps = g.parsed.lab.guide!.steps;
      const checked = steps.filter((s) => s.checks.length > 0).length;
      expect(checked, `${path} checks only ${checked} of ${steps.length} steps`).toBeGreaterThanOrEqual(1);
    }
  });

  it('ships at least one guided lab', () => {
    expect(guided.length).toBeGreaterThan(5);
  });

  it.each(guided.map((g) => [g.path, g] as const))('%s only names devices that the lab has', (_path, g) => {
    if (!g.parsed.ok || !g.parsed.lab.guide) return;
    const lab = g.parsed.lab;
    // A lab that starts empty names the devices the student is told to place.
    if (lab.devices.length === 0) return;
    const names = new Set(lab.devices.map((d) => d.name.toLowerCase()));
    // A step that asks for more devices of a kind can name the ones the student adds, such as Switch1.
    for (const step of lab.guide!.steps) {
      for (const check of step.checks) {
        if (check.kind === 'devices') for (let i = 0; i < check.min; i++) names.add(`${baseName[check.deviceKind]}${i}`.toLowerCase());
      }
    }
    for (const step of lab.guide!.steps) {
      for (const check of step.checks) {
        const named = 'device' in check ? [check.device] : 'a' in check ? [check.a, check.b] : 'from' in check ? [check.from, ...(/^[\d.]+$/.test(check.to) ? [] : [check.to])] : [];
        for (const n of named) expect(names.has(n.toLowerCase()), `${check.label} names ${n}`).toBe(true);
      }
    }
  });

  it('gives every check a label', () => {
    for (const g of guided) {
      if (!g.parsed.ok) continue;
      for (const step of g.parsed.lab.guide!.steps) for (const check of step.checks) expect(check.label.length).toBeGreaterThan(0);
    }
  });
});
