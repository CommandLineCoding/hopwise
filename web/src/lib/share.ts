import { parse, serialize } from './labfile';
import type { LabData } from './types';

/** Share links look like https://host/#v1:<data>. Everything after the colon is the lab, packed. */
const PREFIX = 'v1:';
const READ_ONLY_PREFIX = 'v1r:';
/** A link longer than this is likely to be cut off by chat apps and some browsers. */
export const LINK_LIMIT = 8000;
const MAX_UNPACKED = 2_000_000;

export interface ShareOptions {
  notes: boolean;
  readOnly: boolean;
}

function toBase64Url(bytes: Uint8Array): string {
  let binary = '';
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunk));
  }
  return btoa(binary).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

function fromBase64Url(text: string): Uint8Array {
  const padded = text.replace(/-/g, '+').replace(/_/g, '/') + '='.repeat((4 - (text.length % 4)) % 4);
  const binary = atob(padded);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
  return bytes;
}

async function pipe(bytes: Uint8Array, stream: CompressionStream | DecompressionStream): Promise<Uint8Array> {
  const input = new ReadableStream<BufferSource>({
    start(controller) {
      controller.enqueue(bytes as BufferSource);
      controller.close();
    },
  });
  const reader = input.pipeThrough(stream as ReadableWritablePair<Uint8Array, BufferSource>).getReader();
  const parts: Uint8Array[] = [];
  let total = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    total += value.length;
    if (total > MAX_UNPACKED) {
      await reader.cancel();
      throw new Error('The link unpacks to more than 2 MB.');
    }
    parts.push(value);
  }
  const out = new Uint8Array(total);
  let offset = 0;
  for (const part of parts) {
    out.set(part, offset);
    offset += part.length;
  }
  return out;
}

/** Returns the part that goes after the # sign. */
export async function encodeFragment(lab: LabData, options: ShareOptions): Promise<string> {
  const json = serialize(lab, { notes: options.notes, pretty: false });
  const packed = await pipe(new TextEncoder().encode(json), new CompressionStream('deflate-raw'));
  return (options.readOnly ? READ_ONLY_PREFIX : PREFIX) + toBase64Url(packed);
}

export function isShareFragment(hash: string): boolean {
  const text = hash.replace(/^#/, '');
  return text.startsWith(PREFIX) || text.startsWith(READ_ONLY_PREFIX);
}

export type DecodeResult =
  | { ok: true; lab: LabData; readOnly: boolean }
  | { ok: false; title: string; detail: string };

export async function decodeFragment(hash: string): Promise<DecodeResult> {
  const text = hash.replace(/^#/, '');
  const readOnly = text.startsWith(READ_ONLY_PREFIX);
  if (!readOnly && !text.startsWith(PREFIX)) {
    return { ok: false, title: 'This link does not hold a lab', detail: 'The part after the # sign is not in a form Hopwise knows.' };
  }
  try {
    const packed = fromBase64Url(text.slice(readOnly ? READ_ONLY_PREFIX.length : PREFIX.length));
    const json = new TextDecoder().decode(await pipe(packed, new DecompressionStream('deflate-raw')));
    const parsed = parse(json);
    return parsed.ok ? { ok: true, lab: parsed.lab, readOnly } : parsed;
  } catch {
    return {
      ok: false,
      title: 'This link is damaged',
      detail: 'The lab could not be unpacked. The link may have been cut short when it was copied.',
    };
  }
}

export function linkFor(origin: string, fragment: string): string {
  return `${origin}/#${fragment}`;
}
