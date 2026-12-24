import { parse } from './labfile';
import type { LabData } from './types';

const files = import.meta.glob('../../../labs/prebuilt/*.clc', { query: '?raw', import: 'default', eager: true }) as Record<string, string>;

export interface Example {
  id: string;
  title: string;
  unit: string;
  /** Icons for the preview, left to right. */
  preview: ('pc' | 'switch' | 'router' | 'server')[];
  /** The lab file name without its folder, when this version of Hopwise can run it. */
  file?: string;
  /** Why it cannot be opened yet. */
  needs?: string;
}

export const examples: Example[] = [
  { id: 'two-pcs', title: 'Two PCs and a switch', unit: 'Unit 2: MAC table and ARP', preview: ['pc', 'switch', 'pc'], file: 'two-pcs-and-a-switch.clc' },
  { id: 'rip', title: 'Two routers with RIP', unit: 'Unit 3: routing', preview: ['pc', 'router', 'router', 'pc'], file: 'two-routers-with-rip.clc' },
  { id: 'subnetting', title: 'Subnetting practice', unit: 'Unit 3: addressing', preview: ['router', 'switch', 'switch'], file: 'subnetting-practice.clc' },
  { id: 'dns', title: 'Looking up a name with DNS', unit: 'Unit 5: application layer', preview: ['pc', 'switch', 'server'], file: 'names-with-dns.clc' },
];

export function loadExample(example: Example): LabData | null {
  const entry = Object.entries(files).find(([path]) => example.file && path.endsWith(`/${example.file}`));
  if (!entry) return null;
  const parsed = parse(entry[1]);
  return parsed.ok ? parsed.lab : null;
}
