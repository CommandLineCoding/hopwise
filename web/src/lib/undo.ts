import type { LabData } from './types';

const names = (list: { name: string }[]) => (list.length === 1 ? list[0].name : `${list.length} devices`);

/**
 * A few words for what changed between an older and a newer state of a lab, such as "moved PC0".
 * Undo says what it took back with it.
 */
export function describeChange(older: LabData, newer: LabData): string {
  const oldIds = new Set(older.devices.map((d) => d.id));
  const newIds = new Set(newer.devices.map((d) => d.id));
  const added = newer.devices.filter((d) => !oldIds.has(d.id));
  const removed = older.devices.filter((d) => !newIds.has(d.id));
  if (added.length > 0 && removed.length === 0) return `added ${names(added)}`;
  if (removed.length > 0 && added.length === 0) return `deleted ${names(removed)}`;

  const oldLinks = new Set(older.links.map((l) => l.id));
  const newLinks = new Set(newer.links.map((l) => l.id));
  const linksAdded = newer.links.filter((l) => !oldLinks.has(l.id)).length;
  const linksRemoved = older.links.filter((l) => !newLinks.has(l.id)).length;
  if (linksAdded > 0 && linksRemoved === 0) return linksAdded === 1 ? 'added a cable' : `added ${linksAdded} cables`;
  if (linksRemoved > 0 && linksAdded === 0) return linksRemoved === 1 ? 'removed a cable' : `removed ${linksRemoved} cables`;

  const before = new Map(older.devices.map((d) => [d.id, d]));
  const renamed = newer.devices.filter((d) => before.get(d.id) && before.get(d.id)!.name !== d.name);
  if (renamed.length === 1) return `renamed ${before.get(renamed[0].id)!.name} to ${renamed[0].name}`;
  const moved = newer.devices.filter((d) => {
    const o = before.get(d.id);
    return o && (o.x !== d.x || o.y !== d.y);
  });
  const settings = newer.devices.filter((d) => {
    const o = before.get(d.id);
    return o && JSON.stringify({ ...o, x: 0, y: 0 }) !== JSON.stringify({ ...d, x: 0, y: 0 });
  });
  if (settings.length > 0) return `changed the settings of ${names(settings)}`;
  if (moved.length > 0) return `moved ${names(moved)}`;

  if (newer.notes.length > older.notes.length) return 'added a note';
  if (newer.notes.length < older.notes.length) return 'deleted a note';
  if (JSON.stringify(older.notes) !== JSON.stringify(newer.notes)) return 'changed a note';
  const drawn = (newer.shapes?.length ?? 0) - (older.shapes?.length ?? 0);
  if (drawn > 0) return 'added a drawing';
  if (drawn < 0) return 'deleted a drawing';
  if (JSON.stringify(older.shapes) !== JSON.stringify(newer.shapes)) return 'moved a drawing';
  if (JSON.stringify(older.links) !== JSON.stringify(newer.links)) return 'changed a cable';
  if (JSON.stringify(older.physical) !== JSON.stringify(newer.physical)) return 'changed the floor plan';
  if ((older.labNotes ?? '') !== (newer.labNotes ?? '')) return 'changed the lab notes';
  return 'a change';
}
