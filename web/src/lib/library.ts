import type { IconName } from './kinds';
import { parse, serialize } from './labfile';
import { catalog } from './library-catalog';
import { encodeFragment, linkFor } from './share';
import type { LabData } from './types';

const labFiles = import.meta.glob('../../../labs/**/*.clc', { query: '?raw', import: 'default', eager: true }) as Record<string, string>;
const tomlFiles = import.meta.glob('../../../labs/community/labs.toml', { query: '?raw', import: 'default', eager: true }) as Record<string, string>;

export const UNITS = [
  { n: 1, name: 'Basics' },
  { n: 2, name: 'Data link' },
  { n: 3, name: 'Network' },
  { n: 4, name: 'Transport' },
  { n: 5, name: 'Application' },
] as const;

export const unitLabel = (n: number) => `Unit ${n}: ${UNITS.find((u) => u.n === n)?.name ?? ''}`.trim();

export type Level = 'easy' | 'medium' | 'hard';
export const LEVELS: Level[] = ['easy', 'medium', 'hard'];

export interface LibraryLab {
  id: string;
  title: string;
  unit: number;
  /** The lab file name, without its folder. */
  file: string;
  /** How many devices the lab has. */
  devices: number;
  /** Icons for the preview of a lab on the start page. */
  preview: IconName[];
  covers: string;
  tasks: string[];
  /** How hard the lab is, and about how long it takes. Pre-built labs have both. */
  level?: Level;
  minutes?: number;
  /** GitHub user name, for community labs. */
  author?: string;
  source: 'prebuilt' | 'community';
}


/** The pre-built labs by unit. Inside a unit they keep the order they were written in. */
const EASY = 'easy';
const MEDIUM = 'medium';
const HARD = 'hard';
/** How hard each lab is and about how many minutes it takes, from a short try of each one. */
const effort: Record<string, [Level, number]> = {
  'your-first-ping': [EASY, 10],
  'straight-and-cross-over-cables': [EASY, 10],
  'a-cable-that-is-too-long': [MEDIUM, 20],
  'a-wiring-closet-rack': [MEDIUM, 20],
  'first-ping-and-arp': [EASY, 10],
  'mac-table-fills': [EASY, 10],
  'arp-up-close': [EASY, 15],
  'collision-and-broadcast-domains': [EASY, 15],
  'mac-learning-across-two-switches': [MEDIUM, 15],
  'hub-or-switch-collisions': [MEDIUM, 15],
  'bridge-between-two-segments': [MEDIUM, 15],
  'vlans-on-one-switch': [MEDIUM, 20],
  'spanning-tree-loop': [HARD, 25],
  'home-wifi-network': [MEDIUM, 20],
  'wifi-with-an-access-point': [MEDIUM, 20],
  'wifi-coverage-on-a-floor': [MEDIUM, 25],
  'wrong-subnet': [EASY, 10],
  'router-between-two-lans': [MEDIUM, 20],
  'static-routes': [MEDIUM, 20],
  'static-routes-three-routers': [HARD, 30],
  'two-routers-with-rip': [MEDIUM, 20],
  'rip-a-link-goes-down': [HARD, 25],
  'ospf-in-one-area': [HARD, 30],
  'subnetting-practice': [MEDIUM, 20],
  'router-on-a-stick': [HARD, 30],
  'acl-block-one-host': [HARD, 25],
  'nat-behind-a-home-router': [HARD, 25],
  'troubleshooting-five-faults': [HARD, 40],
  'serial-wan-link': [MEDIUM, 20],
  'tcp-handshake-on-a-capture': [MEDIUM, 15],
  'packet-loss-and-retransmission': [HARD, 25],
  'addresses-from-dhcp': [MEDIUM, 20],
  'names-with-dns': [MEDIUM, 20],
  'dns-and-a-web-server': [MEDIUM, 20],
  'email-between-two-users': [MEDIUM, 20],
  'campus-network': [HARD, 45],
};

/**
 * The pre-built labs by unit. Inside a unit the easiest come first, and Your first ping comes before every
 * other lab. Labs of one level keep the order they were written in.
 */
export const prebuilt: LibraryLab[] = catalog
  .map((l, order) => ({ lab: { ...l, level: effort[l.id]?.[0], minutes: effort[l.id]?.[1] }, order }))
  .sort(
    (a, b) =>
      a.lab.unit - b.lab.unit ||
      LEVELS.indexOf(a.lab.level ?? 'medium') - LEVELS.indexOf(b.lab.level ?? 'medium') ||
      Number(b.lab.id === 'your-first-ping') - Number(a.lab.id === 'your-first-ping') ||
      a.order - b.order,
  )
  .map((x) => x.lab);

/** "Easy, about 10 minutes". */
export function effortLabel(lab: Pick<LibraryLab, 'level' | 'minutes'>): string {
  if (!lab.level || !lab.minutes) return '';
  return `${lab.level.charAt(0).toUpperCase()}${lab.level.slice(1)}, about ${lab.minutes} minutes`;
}

/** The tasks a lab page lists. A guided lab shows its own steps, so the page and the panel agree. */
export function tasksOfEntry(entry: LibraryLab): string[] {
  const lab = labFor(entry);
  return lab?.guide ? lab.guide.steps.map((s) => s.text) : entry.tasks;
}

/** The tasks of a library lab, by the name its file carries. Empty for any other lab. */
export function tasksFor(name: string): string[] {
  const entry = prebuilt.find((l) => l.id === name);
  return entry ? tasksOfEntry(entry) : [];
}

/** The labs that the start page shows before anything is searched for. */
const FEATURED = ['first-ping-and-arp', 'two-routers-with-rip', 'subnetting-practice', 'names-with-dns'];
export const featuredLabs = (): LibraryLab[] => FEATURED.map((id) => prebuilt.find((l) => l.id === id)).filter((l): l is LibraryLab => !!l);

export function labFor(entry: Pick<LibraryLab, 'file' | 'source'>): LabData | null {
  const folder = entry.source === 'community' ? '/labs/community/' : '/labs/prebuilt/';
  const found = Object.entries(labFiles).find(([path]) => path.endsWith(folder + entry.file));
  if (!found) return null;
  const parsed = parse(found[1]);
  return parsed.ok ? parsed.lab : null;
}

/**
 * How many devices a lab has, as text. A lab that starts empty has none to count, so
 * the count is what its guide asks the student to place.
 */
export function deviceCount(entry: LibraryLab): string {
  const plural = (n: number) => `${n} ${n === 1 ? 'device' : 'devices'}`;
  if (entry.devices > 0) return plural(entry.devices);
  const steps = labFor(entry)?.guide?.steps ?? [];
  let toPlace = 0;
  for (const step of steps) for (const check of step.checks) if (check.kind === 'devices') toPlace += check.min;
  return toPlace > 0 ? `${plural(toPlace)} to place` : plural(0);
}

/** One row of the device table on a lab's page. */
export function deviceRows(lab: LabData): { device: string; address: string }[] {
  return lab.devices.map((d) => {
    if (d.kind === 'switch') return { device: d.name, address: 'no address' };
    if (d.router) {
      const list = Object.entries(d.router.interfaces)
        .filter(([, i]) => i.ip)
        .map(([port, i]) => {
          const bits = i.mask.split('.').reduce((n, p) => n + Number(p).toString(2).replace(/0/g, '').length, 0);
          return `${port} ${i.ip}/${bits}`;
        });
      return { device: d.name, address: list.length > 0 ? list.join(', ') : 'not set' };
    }
    const c = d.config;
    if (!c || !c.ip) return { device: d.name, address: 'not set' };
    const prefix = c.mask ? c.mask.split('.').reduce((n, p) => n + Number(p).toString(2).replace(/0/g, '').length, 0) : null;
    return { device: d.name, address: prefix === null ? c.ip : `${c.ip}/${prefix}` };
  });
}

// Community labs

export interface CommunityEntry {
  file: string;
  title: string;
  author: string;
  unit: number;
  summary?: string;
}

/** Reads the [[lab]] blocks of labs.toml. It handles only the simple key = "text" and key = number lines that file uses. */
export function parseCommunityToml(text: string): Record<string, string>[] {
  const blocks: Record<string, string>[] = [];
  for (const line of text.split('\n')) {
    const trimmed = line.trim();
    if (trimmed === '[[lab]]') {
      blocks.push({});
      continue;
    }
    const quoted = /^(\w+)\s*=\s*"(.*)"$/.exec(trimmed);
    const plain = /^(\w+)\s*=\s*(\d+)$/.exec(trimmed);
    const hit = quoted ?? plain;
    if (hit && blocks.length > 0) blocks[blocks.length - 1][hit[1]] = hit[2];
  }
  return blocks;
}

export function communityLabs(): LibraryLab[] {
  const text = Object.values(tomlFiles)[0] ?? '';
  const out: LibraryLab[] = [];
  for (const e of parseCommunityToml(text)) {
    const unit = Number(e.unit);
    if (!e.file || !e.title || !e.author || !(unit >= 1 && unit <= 5)) continue;
    const entry: LibraryLab = {
      id: `community-${e.file.replace(/\.clc$/, '')}`,
      title: e.title,
      unit,
      file: e.file,
      devices: 0,
      preview: [],
      covers: e.summary ?? '',
      tasks: [],
      author: e.author,
      source: 'community',
    };
    const lab = labFor(entry);
    if (!lab) continue;
    entry.devices = lab.devices.length;
    out.push(entry);
  }
  return out;
}

export function findLab(id: string): LibraryLab | undefined {
  return [...prebuilt, ...communityLabs()].find((l) => l.id === id);
}

/** A link that opens the lab in Hopwise, for the Copy link buttons. */
export async function shareLinkFor(lab: LabData): Promise<string> {
  const fragment = await encodeFragment(lab, { notes: true, readOnly: false });
  return linkFor(location.origin, fragment);
}

export function labFileText(lab: LabData): string {
  return serialize(lab);
}
