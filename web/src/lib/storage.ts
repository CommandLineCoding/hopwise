import { parse, serialize } from './labfile';
import type { LabData } from './types';

const RECENT_KEY = 'hopwise:recent';
const AUTOSAVE_PREFIX = 'hopwise:autosave:';
/** Older versions kept one copy for every tab under this key. */
const LEGACY_AUTOSAVE_KEY = 'hopwise:autosave';
const MAX_RECENT = 8;
const MAX_AUTOSAVES = 6;
const AUTOSAVE_DAYS = 30;

/** The id given to the copy that older versions kept, so it can still be offered once. */
export const LEGACY_ID = 'legacy';

/** What a guided lab remembers between visits. It stays in this browser and is never put in a lab file. */
export interface Progress {
  /** Steps with no checks that were ticked by hand. */
  ticked: number[];
  /** Ping checks that had passed. A ping cannot be worked out again after a reload. */
  pinged: string[];
}

export interface RecentLab {
  id: string;
  name: string;
  devices: number;
  openedAt: number;
  json: string;
  progress?: Progress;
}

/** A name for one lab in this browser, so two labs with the same name stay apart. */
export function newLabId(): string {
  try {
    return crypto.randomUUID();
  } catch {
    return `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`;
  }
}

/** A lab is worth keeping once it has a device, a note or drawing on the canvas, or text in the lab notes. */
export function hasContent(lab: LabData): boolean {
  return lab.devices.length > 0 || lab.notes.length > 0 || (lab.shapes?.length ?? 0) > 0 || (lab.labNotes ?? '') !== '';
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

function readProgress(value: unknown): Progress | undefined {
  if (typeof value !== 'object' || value === null) return undefined;
  const v = value as Record<string, unknown>;
  const ticked = Array.isArray(v.ticked) ? v.ticked.filter((n): n is number => Number.isInteger(n) && n >= 0).slice(0, 100) : [];
  const pinged = Array.isArray(v.pinged) ? v.pinged.filter((s): s is string => typeof s === 'string' && s.length < 20).slice(0, 200) : [];
  return ticked.length > 0 || pinged.length > 0 ? { ticked, pinged } : undefined;
}

export function recentLabs(): RecentLab[] {
  const list = readJson<RecentLab[]>(RECENT_KEY);
  if (!Array.isArray(list)) return [];
  return list
    .filter((r) => typeof r?.name === 'string' && typeof r?.json === 'string')
    .map((r) => ({ ...r, id: typeof r.id === 'string' && r.id ? r.id : `name:${r.name}`, progress: readProgress(r.progress) }));
}

/**
 * Keeps a copy of the lab in the Recent list, under its own id. Returns false when the browser would not
 * store it. A lab with nothing in it is not listed.
 */
export function rememberLab(lab: LabData, id: string, progress?: Progress): boolean {
  if (!hasContent(lab)) return true;
  const json = serialize(lab, { pretty: false });
  const entry: RecentLab = { id, name: lab.name, devices: lab.devices.length, openedAt: Date.now(), json, ...(progress ? { progress } : {}) };
  // An untouched copy of a lab that is already listed, such as a library lab opened twice, is not listed twice.
  const rest = recentLabs().filter((r) => r.id !== id && !(r.name === lab.name && r.json === json));
  return writeJson(RECENT_KEY, [entry, ...rest].slice(0, MAX_RECENT));
}

export function openRecent(entry: RecentLab): { lab: LabData; id: string; progress?: Progress } | null {
  const result = parse(entry.json);
  return result.ok ? { lab: result.lab, id: entry.id, progress: entry.progress } : null;
}

export interface Autosave {
  json: string;
  savedAt: number;
  /** True when the lab had changes that were not in a file. */
  unsaved: boolean;
  progress?: Progress;
}

function autosaveKeys(): string[] {
  const keys: string[] = [];
  try {
    for (let i = 0; i < localStorage.length; i++) {
      const key = localStorage.key(i);
      if (key && (key.startsWith(AUTOSAVE_PREFIX) || key === LEGACY_AUTOSAVE_KEY)) keys.push(key);
    }
  } catch {
    // No storage, so no copies.
  }
  return keys;
}

const idOf = (key: string) => (key === LEGACY_AUTOSAVE_KEY ? LEGACY_ID : key.slice(AUTOSAVE_PREFIX.length));
const keyOf = (id: string) => (id === LEGACY_ID ? LEGACY_AUTOSAVE_KEY : AUTOSAVE_PREFIX + id);

/** Removes old copies, and the oldest ones beyond a few, so they do not fill the browser's storage. */
function pruneAutosaves(now = Date.now()) {
  const entries = autosaveKeys()
    .map((key) => ({ key, at: readJson<Autosave>(key)?.savedAt ?? 0 }))
    .sort((a, b) => b.at - a.at);
  entries.forEach((e, i) => {
    if (i >= MAX_AUTOSAVES || now - e.at > AUTOSAVE_DAYS * 86_400_000) {
      try {
        localStorage.removeItem(e.key);
      } catch {
        // Nothing to remove.
      }
    }
  });
}

/** Keeps a copy of one open lab. Each lab has its own entry, so two tabs do not overwrite each other. */
export function writeAutosave(id: string, lab: LabData, unsaved: boolean, progress?: Progress): boolean {
  const ok = writeJson(keyOf(id), { json: serialize(lab, { pretty: false }), savedAt: Date.now(), unsaved, ...(progress ? { progress } : {}) } satisfies Autosave);
  if (ok) pruneAutosaves();
  return ok;
}

/** The most recent copy that has changes that were never saved to a file. */
export function readAutosave(): { id: string; lab: LabData; savedAt: number; progress?: Progress } | null {
  let best: { id: string; lab: LabData; savedAt: number; progress?: Progress } | null = null;
  for (const key of autosaveKeys()) {
    const stored = readJson<Autosave>(key);
    if (!stored || !stored.unsaved) continue;
    const result = parse(stored.json);
    if (!result.ok || !hasContent(result.lab)) continue;
    if (!best || stored.savedAt > best.savedAt) best = { id: idOf(key), lab: result.lab, savedAt: stored.savedAt, progress: readProgress(stored.progress) };
  }
  return best;
}

export function clearAutosave(id: string) {
  try {
    localStorage.removeItem(keyOf(id));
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
