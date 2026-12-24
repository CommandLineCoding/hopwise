/** What Tab does to the line being typed, from the words the device offers for its last word. */
export interface TabResult {
  /** The line after Tab. */
  line: string;
  /** Words to show when more than one fits and nothing more can be filled in. */
  list: string[];
}

function commonPrefix(words: string[]): string {
  let prefix = words[0] ?? '';
  for (const w of words) while (!w.startsWith(prefix)) prefix = prefix.slice(0, -1);
  return prefix;
}

export function tabComplete(line: string, options: string[]): TabResult {
  const start = line.lastIndexOf(' ') + 1;
  const partial = line.slice(start);
  const fits = options.filter((o) => o.toLowerCase().startsWith(partial.toLowerCase()));
  if (fits.length === 0) return { line, list: [] };
  if (fits.length === 1) return { line: `${line.slice(0, start)}${fits[0]} `, list: [] };
  const common = commonPrefix(fits);
  if (common.length > partial.length) return { line: line.slice(0, start) + common, list: [] };
  return { line, list: fits };
}
