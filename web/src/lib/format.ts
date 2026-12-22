const pad = (n: number, width = 2) => String(Math.floor(n)).padStart(width, '0');

/** Simulated time as hh:mm:ss, as shown next to the packet list. */
export function formatClock(us: number): string {
  const total = Math.floor(us / 1_000_000);
  return `${pad(total / 3600)}:${pad((total / 60) % 60)}:${pad(total % 60)}`;
}

/** mm:ss.cc, for traffic lists. */
export function formatStamp(us: number): string {
  const total = us / 1_000_000;
  return `${pad(total / 60)}:${pad(total % 60)}.${pad((total % 1) * 100)}`;
}

/** "6 s", "3 min": how long ago a table entry was made. */
export function formatAge(seconds: number): string {
  return seconds < 120 ? `${seconds} s` : `${Math.floor(seconds / 60)} min`;
}

export function isIPv4(text: string): boolean {
  const parts = text.split('.');
  return parts.length === 4 && parts.every((p) => /^\d{1,3}$/.test(p) && Number(p) <= 255);
}

export function prefixOf(mask: string): number | null {
  if (!isIPv4(mask)) return null;
  const n = mask.split('.').reduce((acc, p) => acc * 256 + Number(p), 0);
  const ones = n.toString(2).padStart(32, '0');
  return /^1*0*$/.test(ones) ? ones.replace(/0/g, '').length : null;
}
