import { beforeEach, describe, expect, it } from 'vitest';
import { ws } from './app';
import { extractConfig, reportHtml } from './report';
import type { LabData } from './types';

const lab = (): LabData => ({
  name: 'report',
  devices: [
    { id: 1, kind: 'router', name: 'R1', x: 0, y: 0, ports: 2 },
    { id: 2, kind: 'pc', name: 'PC0', x: 0, y: 0, config: { ip: '10.0.0.2', mask: '255.255.255.0', gateway: '', dns: '' } },
  ],
  links: [],
  notes: [],
  nextId: 3,
});

beforeEach(() => {
  localStorage.clear();
  ws.lab.load(lab());
});

describe('the printed report', () => {
  it('says who made it, when that was given', () => {
    const html = reportHtml(null, { name: 'Asha Menon', roll: 'IIITK2024', course: 'ICS224' });
    expect(html).toContain('Name: Asha Menon');
    expect(html).toContain('Roll number: IIITK2024');
    expect(html).toContain('Course: ICS224');
  });

  it('has no line for what was left empty, and none at all when nothing was given', () => {
    expect(reportHtml(null, { name: 'Asha', roll: '', course: '' })).not.toContain('Roll number');
    expect(reportHtml(null)).not.toContain('class="who"');
  });

  it('does not let a name write markup', () => {
    expect(reportHtml(null, { name: '<script>x</script>', roll: '', course: '' })).not.toContain('<script>x');
  });

  it('has the configuration of each router and switch that was given one', () => {
    const html = reportHtml(null, undefined, { 1: 'hostname R1\nip route 0.0.0.0 0.0.0.0 10.0.0.1' });
    expect(html).toContain('Configuration of the routers and switches');
    expect(html).toContain('<h3>R1</h3><pre>hostname R1\nip route 0.0.0.0 0.0.0.0 10.0.0.1</pre>');
    expect(html).not.toContain('<h3>PC0</h3>');
  });

  it('has no configuration section when there is none', () => {
    expect(reportHtml(null)).not.toContain('Configuration of the routers');
  });

  it('keeps what it was given out of the browser storage', () => {
    reportHtml(null, { name: 'Asha', roll: '1', course: 'x' });
    expect(localStorage.length).toBe(0);
  });
});

describe('the configuration taken from the terminal', () => {
  it('starts at the header and stops at the last line, without the prompts', () => {
    const out = 'R1# show running-config\r\nBuilding configuration...\r\n\r\nCurrent configuration:\r\n!\r\nhostname R1\r\n!\r\nend\r\nR1# ';
    expect(extractConfig(out)).toBe('Building configuration...\n\nCurrent configuration:\n!\nhostname R1\n!\nend');
  });

  it('gives what there is when the header is missing', () => {
    expect(extractConfig('hostname S1\nend\nS1# ')).toBe('hostname S1\nend');
  });
});
