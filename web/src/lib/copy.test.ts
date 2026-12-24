import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { chapters, type Block } from './guide';

const sections = chapters.flatMap((c) => c.sections);
const textOf = (blocks: Block[]) =>
  blocks
    .map((b) => (b.t === 'p' ? b.text : b.t === 'table' ? [...b.head, ...b.rows.flat()].join(' ') : b.t === 'steps' ? b.items.join(' ') : b.t === 'figure' ? b.caption : b.t === 'code' ? b.text : ''))
    .join('\n');
const section = (id: string) => textOf(sections.find((s) => s.id === id)!.blocks);
const all = sections.map((s) => textOf(s.blocks)).join('\n');
const source = (file: string) => readFileSync(new URL(file, import.meta.url), 'utf8');

describe('the guide says what Hopwise does now', () => {
  it('does not say that port forwarding is missing', () => {
    expect(section('3.11')).not.toMatch(/Port forwarding and a firewall are not in this version/);
    expect(section('3.11')).toMatch(/section 3\.17/);
  });

  it('does not say that lost data is never sent again', () => {
    expect(section('3.12')).not.toMatch(/does not lose frames/);
    expect(section('3.12')).toMatch(/section 3\.18/);
  });

  it('gives the real reason OSPF leaves out acknowledgements', () => {
    expect(section('3.14')).not.toMatch(/does not lose frames/);
    expect(section('3.14')).toMatch(/to keep OSPF simple/);
  });

  it('lists the tabs of every kind of device, and what the Config tab of a switch holds', () => {
    const text = section('3.1');
    for (const word of ['Services', 'Wireless', 'access point', 'cloud', 'bridge', 'VLANs', 'spanning tree']) expect(text).toContain(word);
  });

  it('explains all four route marks', () => {
    const text = section('3.4');
    expect(text).toMatch(/marked R/);
    expect(text).toMatch(/marked O/);
  });

  it('has the VLAN, trunk and spanning tree commands in the switch table', () => {
    const text = section('3.9');
    for (const word of ['show vlan brief', 'show interfaces trunk', 'show spanning-tree', 'switchport mode trunk', 'switchport access vlan', 'spanning-tree priority']) expect(text).toContain(word);
  });

  it('gives the Wi-Fi range in metres once a device is on the floor plan', () => {
    expect(section('3.10')).toMatch(/18 m, 32 m and 43 m/);
    expect(section('3.10')).toMatch(/section 3\.20/);
  });

  it('does not say that some labs need a later version', () => {
    expect(section('5.3')).not.toMatch(/later version/);
  });

  it('points only at sections that exist', () => {
    const ids = new Set(sections.map((s) => s.id));
    for (const m of all.matchAll(/section (\d+\.\d+)/g)) expect(ids.has(m[1]), `section ${m[1]} does not exist`).toBe(true);
  });
});

describe('the pages say what they can do', () => {
  it('does not promise that every example is ready to run', () => {
    expect(source('../components/Start.svelte')).not.toMatch(/ready to run/);
    expect(source('../components/Start.svelte')).toMatch(/Some need setting up/);
  });

  it('names more than three commands in the terminal hint', () => {
    expect(source('../components/TerminalView.svelte')).toMatch(/traceroute, nslookup, curl and dhclient/);
  });
});
