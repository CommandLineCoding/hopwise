import { parse, serialize } from './labfile';
import type { LabData } from './types';

const RECENT_KEY = 'hopwise:recent';
const AUTOSAVE_KEY = 'hopwise:autosave';
const MAX_RECENT = 8;

export interface RecentLab {
  name: string;
  devices: number;
  openedAt: number;
  json: string;
}

function readJson<T>(key: string): T | null {
  try {
    const raw = localStorage.getItem(key);
    return raw ? (JSON.parse(raw) as T) : null;
  } catch {
    return null;
  }
}

function writeJson(key: string, value: unknown): boolean {
  try {
    localStorage.setItem(key, JSON.stringify(value));
    return true;
  } catch {
    return false;
  }
}

export function recentLabs(): RecentLab[] {
  const list = readJson<RecentLab[]>(RECENT_KEY);
  return Array.isArray(list) ? list.filter((r) => typeof r?.name === 'string' && typeof r?.json === 'string') : [];
}

export function rememberLab(lab: LabData) {
  const entry: RecentLab = { name: lab.name, devices: lab.devices.length, openedAt: Date.now(), json: serialize(lab, { pretty: false }) };
  const rest = recentLabs().filter((r) => r.name !== lab.name);
  writeJson(RECENT_KEY, [entry, ...rest].slice(0, MAX_RECENT));
}

export function openRecent(entry: RecentLab): LabData | null {
  const result = parse(entry.json);
  return result.ok ? result.lab : null;
}

export interface Autosave {
  json: string;
  savedAt: number;
  /** True when the lab had changes that were not in a file. */
  unsaved: boolean;
}

export function writeAutosave(lab: LabData, unsaved: boolean) {
  writeJson(AUTOSAVE_KEY, { json: serialize(lab, { pretty: false }), savedAt: Date.now(), unsaved } satisfies Autosave);
}

export function readAutosave(): { lab: LabData; savedAt: number } | null {
  const stored = readJson<Autosave>(AUTOSAVE_KEY);
  if (!stored || !stored.unsaved) return null;
  const result = parse(stored.json);
  return result.ok && result.lab.devices.length > 0 ? { lab: result.lab, savedAt: stored.savedAt } : null;
}

export function clearAutosave() {
  try {
    localStorage.removeItem(AUTOSAVE_KEY);
  } catch {
    // Nothing to clear.
  }
}

/** "Today, 10:12 PM", "Yesterday", or a short date. */
export function describeTime(when: number, now = Date.now()): string {
  const date = new Date(when);
  const today = new Date(now);
  const startOf = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const days = Math.round((startOf(today) - startOf(date)) / 86_400_000);
  if (days <= 0) return `Today, ${date.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' })}`;
  if (days === 1) return 'Yesterday';
  return date.toLocaleDateString([], { month: 'short', day: 'numeric' });
}
