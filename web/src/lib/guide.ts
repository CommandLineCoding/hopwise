
/** Text between backticks is shown as code. */
export type Block =
  | { t: 'p'; text: string }
  | { t: 'figure'; src: string; alt: string; label: string; caption: string; width?: number }
  | { t: 'steps'; items: string[] }
  | { t: 'code'; text: string }
  | { t: 'table'; head: string[]; rows: string[][] };

export interface Section {
  id: string;
  num: string;
  title: string;
  blocks: Block[];
}

export interface Chapter {
  n: number;
  title: string;
  lead: string;
  sections: Section[];
  summary: string[];
}

import { chapter1 } from './guide/chapter1';
import { chapter2 } from './guide/chapter2';
import { chapter3 } from './guide/chapter3';
import { chapter4 } from './guide/chapter4';
import { chapter5 } from './guide/chapter5';

export const chapters: Chapter[] = [chapter1, chapter2, chapter3, chapter4, chapter5];

export interface GuideHit {
  chapter: number;
  section: string;
  title: string;
  snippet: string;
}

const plain = (text: string) => text.replace(/`/g, '');

function sectionText(section: Section): string {
  const parts: string[] = [section.title];
  for (const b of section.blocks) {
    if (b.t === 'p') parts.push(plain(b.text));
    else if (b.t === 'steps') parts.push(...b.items.map(plain));
    else if (b.t === 'table') parts.push(...b.rows.flat().map(plain));
    else if (b.t === 'figure') parts.push(b.caption);
  }
  return parts.join(' ');
}

/** Finds sections that contain every word of the query. */
export function searchGuide(query: string): GuideHit[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return [];
  const hits: GuideHit[] = [];
  for (const chapter of chapters) {
    for (const section of chapter.sections) {
      const text = sectionText(section);
      const lower = text.toLowerCase();
      if (!words.every((w) => lower.includes(w))) continue;
      const at = Math.max(0, lower.indexOf(words[0]) - 40);
      const snippet = (at > 0 ? '…' : '') + text.slice(at, at + 120).trim() + (at + 120 < text.length ? '…' : '');
      hits.push({ chapter: chapter.n, section: section.id, title: `${section.num} ${section.title}`, snippet });
    }
  }
  return hits.slice(0, 8);
}

/** A long chapter is shown as several pages. The sections keep their numbers. */
export interface GuidePart {
  chapter: number;
  /** The last part of the address, such as protocols in /guide/3/protocols. The first part has none. */
  slug: string;
  title: string;
  from: string;
  to: string;
}

export const guideParts: GuidePart[] = [
  { chapter: 3, slug: 'devices', title: 'Devices and their command lines', from: '3.1', to: '3.11' },
  { chapter: 3, slug: 'protocols', title: 'Protocols', from: '3.12', to: '3.18' },
  { chapter: 3, slug: 'physical', title: 'Serial links and the Physical view', from: '3.19', to: '3.20' },
];

const order = (id: string) => id.split('.').map(Number).reduce((n, p) => n * 1000 + p, 0);

export const partsOf = (chapter: number) => guideParts.filter((p) => p.chapter === chapter);

/** The part that holds a section, or undefined when its chapter is one page. */
export function partOfSection(id: string): GuidePart | undefined {
  return guideParts.find((p) => order(id) >= order(p.from) && order(id) <= order(p.to));
}

/** The sections of a chapter that a page shows. A chapter that is one page shows them all. */
export function sectionsOnPage(chapter: Chapter, slug?: string): Section[] {
  const parts = partsOf(chapter.n);
  if (parts.length === 0) return chapter.sections;
  const part = parts.find((p) => p.slug === slug) ?? parts[0];
  return chapter.sections.filter((s) => partOfSection(s.id)?.slug === part.slug);
}

/** The address of a section. The first part of a chapter has the address of the chapter, so old links still work. */
export function guideAddress(chapter: number, section?: string): string {
  const part = section ? partOfSection(section) : undefined;
  const base = part && part.slug !== partsOf(chapter)[0]?.slug ? `/guide/${chapter}/${part.slug}` : `/guide/${chapter}`;
  return section ? `${base}#s${section}` : base;
}
