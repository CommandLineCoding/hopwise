const KEY = 'hopwise:finished';

function read(): string[] {
  try {
    const list = JSON.parse(localStorage.getItem(KEY) ?? '[]') as unknown;
    return Array.isArray(list) ? list.filter((x): x is string => typeof x === 'string') : [];
  } catch {
    return [];
  }
}

/** Notes that every step of a guided lab was done. The name is the lab's file name without .clc. It stays in this browser. */
export function markFinished(name: string) {
  const list = read();
  if (list.includes(name)) return;
  try {
    localStorage.setItem(KEY, JSON.stringify([...list, name].slice(-200)));
  } catch {
    // Not kept. Nothing depends on it.
  }
}

export function isFinished(name: string): boolean {
  return read().includes(name);
}
