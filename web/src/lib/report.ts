import { ws } from './app';
import { withLeases } from './addressing';
import { formatAddress } from './cidr';
import { guided } from './guided.svelte';
import { sim } from './sim.svelte';
import { tasksFor } from './library';
import { isHost } from './types';

const escape = (text: string) => text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

function blobToDataUrl(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(blob);
  });
}

/** Gives up on slow work, so that a report is still made when the picture or a device is slow to answer. */
function within<T>(work: Promise<T>, ms: number): Promise<T> {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error('timed out')), ms);
    work.then(
      (value) => {
        clearTimeout(timer);
        resolve(value);
      },
      (error) => {
        clearTimeout(timer);
        reject(error);
      },
    );
  });
}

/** Who wrote the report. It is asked for when the report is printed, and it is not kept anywhere. */
export interface Author {
  name: string;
  roll: string;
  course: string;
}

/** The settings of a router or a switch, from what `show running-config` printed. The prompts and the header are left out. */
export function extractConfig(output: string): string {
  const text = output.replace(/\r/g, '');
  const start = text.indexOf('Building configuration');
  const from = start >= 0 ? text.slice(start) : text;
  const lines = from.split('\n');
  // The prompt of the next command can follow the closing `end`.
  const end = lines.findIndex((l) => l.trim() === 'end');
  return (end >= 0 ? lines.slice(0, end + 1) : lines).join('\n').trim();
}

/** The lab as a page of plain HTML, for a printer or a PDF. */
export function reportHtml(picture: string | null, author?: Author, configs: Record<number, string> = {}): string {
  const lab = ws.lab;
  const devices = withLeases(lab.devices, (id) => sim.pcSnapshot(id));
  const rows = devices.map((d) => {
    let address = '';
    if (d.config && isHost(d.kind)) address = d.config.ip ? `${d.config.ip}${d.config.mask ? ' / ' + d.config.mask : ''}` : d.config.dhcp ? 'DHCP, no address yet' : 'not set';
    if (d.router) address = Object.entries(d.router.interfaces).filter(([, i]) => i.ip).map(([port, i]) => `${port} ${formatAddress(i.ip, i.mask)}`).join(', ') || 'not set';
    if (d.home?.address) address = `${d.home.address}`;
    return `<tr><td>${escape(d.name)}</td><td>${escape(d.kind.replace('_', ' '))}</td><td>${escape(address)}</td><td>${escape(d.config?.gateway ?? '')}</td></tr>`;
  });
  const nameOf = (id: number) => lab.devices.find((d) => d.id === id)?.name ?? '?';
  const cables = lab.links.map((l) => `<tr><td>${escape(nameOf(l.a.device))} ${escape(l.a.port)}</td><td>${escape(nameOf(l.b.device))} ${escape(l.b.port)}</td><td>${l.cable === 'cross' ? 'cross-over' : l.cable === 'serial' ? 'serial' : 'straight-through'}</td></tr>`);

  let steps = '';
  const guide = lab.guide;
  if (guide) {
    const items = guide.steps.map((s, i) => {
      const ok = guided.stepDone(guide, i);
      const checks = s.checks
        .map((c, n) => {
          const r = guided.result(i, n);
          const state = r ? (r.ok ? 'passed' : 'failed') : 'not checked';
          return `<li>${escape(c.label)}: ${state}${r && !r.ok && r.detail ? `<br><small>${escape(r.detail)}</small>` : ''}</li>`;
        })
        .join('');
      return `<li><strong>${ok ? 'Done' : 'Not done'}:</strong> ${escape(s.text)}${checks ? `<ul>${checks}</ul>` : ''}</li>`;
    });
    steps = `<h2>${escape(guide.title)}: ${guided.done(guide)} of ${guide.steps.length} steps done</h2><ol>${items.join('')}</ol>`;
  } else {
    const tasks = tasksFor(lab.name);
    if (tasks.length > 0) steps = `<h2>Tasks</h2><ol>${tasks.map((t) => `<li>${escape(t)}</li>`).join('')}</ol>`;
  }

  const who = [author?.name && `Name: ${author.name}`, author?.roll && `Roll number: ${author.roll}`, author?.course && `Course: ${author.course}`].filter(Boolean) as string[];
  const settings = lab.devices
    .filter((d) => configs[d.id])
    .map((d) => `<h3>${escape(d.name)}</h3><pre>${escape(configs[d.id])}</pre>`)
    .join('');
  const notes = lab.labNotes ? `<h2>Notes</h2><p class="notes">${escape(lab.labNotes)}</p>` : '';
  const canvasNotes = lab.notes.length > 0 ? `<h2>Labels on the canvas</h2><ul>${lab.notes.map((n) => `<li>${escape(n.text)}</li>`).join('')}</ul>` : '';
  return `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>${escape(lab.name)}: lab report</title>
<style>
  body { font: 14px/1.5 Inter, system-ui, sans-serif; color: #1c1c1c; margin: 24px; }
  h1 { font-size: 22px; margin: 0 0 4px; }
  h2 { font-size: 16px; margin: 22px 0 6px; }
  table { width: 100%; border-collapse: collapse; font-size: 13px; }
  th, td { text-align: left; padding: 4px 8px 4px 0; border-bottom: 1px solid #ddd; vertical-align: top; }
  img { max-width: 100%; border: 1px solid #ddd; }
  .meta { color: #555; }
  .notes { white-space: pre-wrap; }
  small { color: #555; }
  h3 { font-size: 14px; margin: 14px 0 4px; }
  pre { margin: 0; padding: 8px; background: #f4f4f2; border: 1px solid #ddd; font: 12px/1.4 'JetBrains Mono', ui-monospace, monospace; white-space: pre-wrap; }
  .who { margin: 0 0 8px; font-weight: 600; }
  @media print { body { margin: 0; } h2 { break-after: avoid; } table, li { break-inside: avoid; } }
</style></head><body>
<h1>${escape(lab.name)}</h1>
<p class="meta">Lab report, ${new Date().toLocaleDateString()}</p>
${who.length > 0 ? `<p class="who">${who.map(escape).join('<br>')}</p>` : ''}
${picture ? `<img src="${picture}" alt="The lab on the canvas">` : ''}
${steps}
<h2>Devices</h2>
<table><thead><tr><th>Name</th><th>Type</th><th>Address</th><th>Gateway</th></tr></thead><tbody>${rows.join('')}</tbody></table>
<h2>Cables</h2>
<table><thead><tr><th>From</th><th>To</th><th>Cable</th></tr></thead><tbody>${cables.join('')}</tbody></table>
${settings ? `<h2>Configuration of the routers and switches</h2>${settings}` : ''}
${canvasNotes}
${notes}
</body></html>`;
}

/** Builds the report, shows it to the printer, and removes it again. */
export async function printReport(author?: Author): Promise<void> {
  if (ws.lab.guide) await within(guided.run(ws.lab), 8000).catch(() => undefined);
  // What a lab record asks for: the configuration of each router and switch.
  const configs: Record<number, string> = {};
  for (const d of ws.lab.devices) {
    if (d.kind !== 'router' && d.kind !== 'switch') continue;
    try {
      const out = await within(sim.probe(d.id, ['enable', 'show running-config']), 4000);
      const text = extractConfig(out);
      if (text) configs[d.id] = text;
    } catch {
      // A device without a command line has no configuration to print.
    }
  }
  let picture: string | null = null;
  try {
    const blob = await within(Promise.resolve(ws.canvas?.exportPng()), 5000);
    if (blob) picture = await blobToDataUrl(blob);
  } catch {
    picture = null;
  }
  const frame = document.createElement('iframe');
  frame.setAttribute('aria-hidden', 'true');
  frame.style.cssText = 'position:fixed;right:0;bottom:0;width:0;height:0;border:0;';
  frame.srcdoc = reportHtml(picture, author, configs);
  frame.onload = () => {
    const win = frame.contentWindow;
    if (!win) return;
    win.addEventListener('afterprint', () => frame.remove());
    win.focus();
    win.print();
  };
  document.body.appendChild(frame);
}
