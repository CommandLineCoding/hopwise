import { describe, expect, it } from 'vitest';
import { fileNameFor, labNameFromFile, parse, serialize } from './labfile';
import type { LabData } from './types';

const sample = (): LabData => ({
  name: 'two-pcs',
  devices: [
    { id: 1, kind: 'pc', name: 'PC0', x: 100, y: 200, config: { ip: '192.168.1.10', mask: '255.255.255.0', gateway: '', dns: '' } },
    { id: 2, kind: 'switch', name: 'Switch0', x: 300, y: 200 },
  ],
  links: [{ id: 3, a: { device: 1, port: 'eth0' }, b: { device: 2, port: 'fa0/1' }, cable: 'straight' }],
  notes: [{ id: 4, x: 10, y: 20, text: '192.168.1.0/24' }],
  nextId: 5,
});

describe('lab files', () => {
  it('round trips a lab', () => {
    const result = parse(serialize(sample()));
    expect(result.ok).toBe(true);
    if (result.ok) expect(result.lab).toEqual(sample());
  });

  it('can leave notes out', () => {
    const result = parse(serialize(sample(), { notes: false }));
    expect(result.ok && result.lab.notes).toEqual([]);
  });

  it.each([
    ['not json', 'hello'],
    ['wrong format', JSON.stringify({ format: 'other', version: 1 })],
    ['array', '[]'],
  ])('refuses %s', (_label, text) => {
    const result = parse(text);
    expect(result.ok).toBe(false);
    if (!result.ok) expect(result.title).toBe('This is not a Hopwise lab');
  });

  it('refuses a newer version', () => {
    const result = parse(JSON.stringify({ format: 'hopwise-lab', version: 9, devices: [], links: [] }));
    expect(result.ok).toBe(false);
    if (!result.ok) expect(result.title).toContain('newer');
  });

  it('names the device it cannot open', () => {
    const data = JSON.parse(serialize(sample()));
    data.devices[1].kind = 'access-point';
    const result = parse(JSON.stringify(data));
    expect(result.ok).toBe(false);
    if (!result.ok) expect(result.detail).toContain('Switch0');
  });

  it('refuses cables to devices that are not there', () => {
    const data = JSON.parse(serialize(sample()));
    data.links[0].b.device = 99;
    expect(parse(JSON.stringify(data)).ok).toBe(false);
  });

  it('refuses two cables on one port', () => {
    const data = JSON.parse(serialize(sample()));
    data.links.push({ id: 6, a: { device: 1, port: 'eth0' }, b: { device: 2, port: 'fa0/2' }, cable: 'straight' });
    expect(parse(JSON.stringify(data)).ok).toBe(false);
  });

  it('repairs a low nextId so new items never reuse an id', () => {
    const data = JSON.parse(serialize(sample()));
    data.nextId = 1;
    const result = parse(JSON.stringify(data));
    expect(result.ok && result.lab.nextId).toBe(5);
  });

  it('builds file names', () => {
    expect(fileNameFor('my lab')).toBe('my lab.clc');
    expect(fileNameFor('a/b:c.clc')).toBe('a-b-c.clc');
    expect(fileNameFor('  ')).toBe('untitled.clc');
    expect(labNameFromFile('lan.clc')).toBe('lan');
  });
});

describe('lab files with more devices', () => {
  it('keeps the port count of a hub and the settings of a laptop', () => {
    const lab: LabData = {
      name: 'mixed',
      devices: [
        { id: 1, kind: 'laptop', name: 'Laptop0', x: 0, y: 0, config: { ip: '10.0.0.1', mask: '255.255.255.0', gateway: '', dns: '' } },
        { id: 2, kind: 'hub', name: 'Hub0', x: 100, y: 0, ports: 12 },
        { id: 3, kind: 'bridge', name: 'Bridge0', x: 200, y: 0 },
        { id: 4, kind: 'server', name: 'Server0', x: 300, y: 0, config: { ip: '', mask: '', gateway: '', dns: '' }, services: { dhcp: { enabled: false, first: '', size: 50 }, dns: { enabled: false, records: [] }, http: { enabled: false, page: '' }, email: { enabled: false, domain: 'lab.local', users: [] } } },
      ],
      links: [],
      notes: [],
      nextId: 5,
    };
    const result = parse(serialize(lab));
    expect(result.ok && result.lab).toEqual(lab);
  });

  it('falls back to six ports when a hub size is nonsense', () => {
    const text = JSON.stringify({ format: 'hopwise-lab', version: 1, devices: [{ id: 1, kind: 'hub', name: 'Hub0', x: 0, y: 0, ports: 999 }], links: [] });
    const result = parse(text);
    expect(result.ok && result.lab.devices[0].ports).toBe(6);
  });
});

describe('router settings in lab files', () => {
  it('round trips interfaces and static routes', () => {
    const lab: LabData = {
      name: 'routed',
      devices: [
        {
          id: 1,
          kind: 'router',
          name: 'R1',
          x: 0,
          y: 0,
          ports: 2,
          router: {
            interfaces: {
              'g0/0': { ip: '192.168.1.1', mask: '255.255.255.0', up: true },
              'g0/1': { ip: '', mask: '', up: false },
            },
            routes: [{ network: '192.168.3.0', mask: '255.255.255.0', nextHop: '10.0.0.2' }],
            rip: { enabled: true, networks: ['192.168.1.0', '10.0.0.0'] },
          },
        },
      ],
      links: [],
      notes: [],
      nextId: 2,
    };
    const result = parse(serialize(lab));
    expect(result.ok && result.lab).toEqual(lab);
  });

  it('fills in interfaces a damaged file leaves out', () => {
    const text = JSON.stringify({ format: 'hopwise-lab', version: 1, devices: [{ id: 1, kind: 'router', name: 'R1', x: 0, y: 0, ports: 4 }], links: [] });
    const result = parse(text);
    expect(result.ok && Object.keys(result.lab.devices[0].router!.interfaces)).toEqual(['g0/0', 'g0/1', 'g0/2', 'g0/3']);
  });
});

describe('DHCP in lab files', () => {
  it('round trips a pool, DNS records and a client set to DHCP', () => {
    const lab: LabData = {
      name: 'dhcp',
      devices: [
        { id: 1, kind: 'pc', name: 'PC0', x: 0, y: 0, config: { ip: '', mask: '', gateway: '', dns: '', dhcp: true } },
        { id: 2, kind: 'server', name: 'Server0', x: 100, y: 0, config: { ip: '192.168.1.2', mask: '255.255.255.0', gateway: '', dns: '' }, services: { dhcp: { enabled: true, first: '192.168.1.100', size: 20 }, dns: { enabled: true, records: [{ name: 'www.lab.local', ip: '192.168.1.2' }] }, http: { enabled: false, page: '' }, email: { enabled: false, domain: 'lab.local', users: [] } } },
      ],
      links: [],
      notes: [],
      nextId: 3,
    };
    const result = parse(serialize(lab));
    expect(result.ok && result.lab).toEqual(lab);
  });

  it('opens a server saved before services existed with DHCP off', () => {
    const text = JSON.stringify({ format: 'hopwise-lab', version: 1, devices: [{ id: 1, kind: 'server', name: 'Server0', x: 0, y: 0, config: { ip: '10.0.0.2', mask: '255.0.0.0' } }], links: [] });
    const result = parse(text);
    expect(result.ok && result.lab.devices[0].services).toEqual({ dhcp: { enabled: false, first: '', size: 50 }, dns: { enabled: false, records: [] }, http: { enabled: false, page: '' }, email: { enabled: false, domain: 'lab.local', users: [] } });
  });

  it('ignores a pool size that makes no sense', () => {
    const text = JSON.stringify({ format: 'hopwise-lab', version: 1, devices: [{ id: 1, kind: 'server', name: 'Server0', x: 0, y: 0, services: { dhcp: { enabled: true, first: '10.0.0.5', size: 9000 } } }], links: [] });
    const result = parse(text);
    expect(result.ok && result.lab.devices[0].services?.dhcp.size).toBe(50);
  });
});

describe('DNS records in lab files', () => {
  it('drops records that are not a name and an address, and caps the list', () => {
    const records = [{ name: 'a.lab', ip: '10.0.0.1' }, { name: 5, ip: '1' }, 'x', { name: 'b.lab' }, ...Array.from({ length: 100 }, (_, i) => ({ name: `h${i}.lab`, ip: '10.0.0.9' }))];
    const text = JSON.stringify({ format: 'hopwise-lab', version: 1, devices: [{ id: 1, kind: 'server', name: 'Server0', x: 0, y: 0, services: { dns: { enabled: true, records } } }], links: [] });
    const result = parse(text);
    const dns = result.ok ? result.lab.devices[0].services?.dns : undefined;
    expect(dns?.enabled).toBe(true);
    expect(dns?.records.length).toBe(64);
    expect(dns?.records[0]).toEqual({ name: 'a.lab', ip: '10.0.0.1' });
  });
});

describe('OSPF in lab files', () => {
  const open = (ospf: unknown) => {
    const text = JSON.stringify({ format: 'hopwise-lab', version: 1, devices: [{ id: 1, kind: 'router', name: 'R1', x: 0, y: 0, ports: 2, router: { interfaces: {}, routes: [], rip: { enabled: false, networks: [] }, ospf } }], links: [] });
    const result = parse(text);
    return result.ok ? result.lab.devices[0].router?.ospf : undefined;
  };
  it('keeps the process and the network statements', () => {
    expect(open({ enabled: true, process: 7, networks: [{ network: '10.0.0.0', wildcard: '0.255.255.255' }, { network: 5 }] })).toEqual({ enabled: true, process: 7, networks: [{ network: '10.0.0.0', wildcard: '0.255.255.255' }] });
  });
  it('leaves OSPF out when it is off or missing', () => {
    expect(open({ enabled: false, process: 1, networks: [] })).toBeUndefined();
    expect(open(undefined)).toBeUndefined();
  });
  it('uses process 1 when the number is wrong', () => {
    expect(open({ enabled: true, process: 0, networks: [] })?.process).toBe(1);
  });
});

describe('configuration lines in lab files', () => {
  const open = (router: unknown, sw: unknown) => {
    const text = JSON.stringify({ format: 'hopwise-lab', version: 1, devices: [{ id: 1, kind: 'router', name: 'R1', x: 0, y: 0, ports: 2, router }, { id: 2, kind: 'switch', name: 'S1', x: 0, y: 0, switch: sw }], links: [] });
    const result = parse(text);
    return result.ok ? result.lab.devices : [];
  };
  it('keeps the lines of a router and a switch, and only text', () => {
    const [r, s] = open({ interfaces: {}, routes: [], rip: { enabled: false, networks: [] }, config: ['interface g0/0', ' description To R2', 7, 'exit'] }, { shutdown: [], config: ['interface fa0/1', ' description PC0', 'exit'] });
    expect(r.router?.config).toEqual(['interface g0/0', ' description To R2', 'exit']);
    expect(s.switch).toEqual({ shutdown: [], config: ['interface fa0/1', ' description PC0', 'exit'] });
  });
  it('opens a file saved before the lines existed', () => {
    const [r, s] = open({ interfaces: {}, routes: [], rip: { enabled: false, networks: [] } }, { shutdown: [] });
    expect(r.router?.config).toBeUndefined();
    expect(s.switch).toBeUndefined();
  });
  it('keeps a line on one line, and caps how many there are', () => {
    const [r] = open({ config: ['description a\nend', ...Array.from({ length: 400 }, () => 'exit')] }, undefined);
    expect(r.router?.config?.[0]).toBe('description a end');
    expect(r.router?.config).toHaveLength(256);
  });
});

describe('mail in lab files', () => {
  const read = (services: unknown, mail?: unknown) => {
    const text = JSON.stringify({ format: 'hopwise-lab', version: 1, devices: [{ id: 1, kind: 'server', name: 'Server0', x: 0, y: 0, services, mail }, { id: 2, kind: 'pc', name: 'PC0', x: 0, y: 0, mail }], links: [] });
    const result = parse(text);
    return result.ok ? result.lab.devices : [];
  };
  it('keeps the domain and the users of a mail server', () => {
    const [server] = read({ email: { enabled: true, domain: 'school.test', users: ['alice', 'bob', 7] } });
    expect(server.services?.email).toEqual({ enabled: true, domain: 'school.test', users: ['alice', 'bob'] });
  });
  it('opens a server saved without mail with mail off', () => {
    const [server] = read({});
    expect(server.services?.email).toEqual({ enabled: false, domain: 'lab.local', users: [] });
  });
  it('keeps the account of a client and leaves out an empty one', () => {
    const [, pc] = read({}, { address: 'alice@lab.local', server: 'mail.lab.local' });
    expect(pc.mail).toEqual({ address: 'alice@lab.local', server: 'mail.lab.local' });
    const [, none] = read({}, { address: '', server: '' });
    expect(none.mail).toBeUndefined();
  });
});

describe('web page in lab files', () => {
  const open = (http: unknown) => {
    const text = JSON.stringify({ format: 'hopwise-lab', version: 1, devices: [{ id: 1, kind: 'server', name: 'Server0', x: 0, y: 0, services: { http } }], links: [] });
    const result = parse(text);
    return result.ok ? result.lab.devices[0].services?.http : undefined;
  };
  it('keeps the switch and the page text', () => {
    expect(open({ enabled: true, page: 'Hello' })).toEqual({ enabled: true, page: 'Hello' });
  });
  it('cuts a page that is too long and ignores wrong types', () => {
    expect(open({ enabled: true, page: 'x'.repeat(5000) })?.page.length).toBe(2000);
    expect(open({ enabled: 'yes', page: 7 })).toEqual({ enabled: false, page: '' });
  });
});

describe('switch settings in lab files', () => {
  it('keeps the ports that were shut down', () => {
    const lab: LabData = {
      name: 'sw',
      devices: [{ id: 1, kind: 'switch', name: 'Core', x: 0, y: 0, switch: { shutdown: ['fa0/3', 'g0/1'] } }],
      links: [],
      notes: [],
      nextId: 2,
    };
    const result = parse(serialize(lab));
    expect(result.ok && result.lab).toEqual(lab);
  });

  it('drops port names the switch does not have, and repeats', () => {
    const text = JSON.stringify({ format: 'hopwise-lab', version: 1, devices: [{ id: 1, kind: 'switch', name: 'S', x: 0, y: 0, switch: { shutdown: ['fa0/3', 'fa0/3', 'fa0/99', 7, 'eth0'] } }], links: [] });
    const result = parse(text);
    expect(result.ok && result.lab.devices[0].switch).toEqual({ shutdown: ['fa0/3'] });
  });

  it('opens an older switch with every port on', () => {
    const text = JSON.stringify({ format: 'hopwise-lab', version: 1, devices: [{ id: 1, kind: 'switch', name: 'S', x: 0, y: 0 }], links: [] });
    const result = parse(text);
    expect(result.ok && result.lab.devices[0].switch).toBeUndefined();
  });
});

describe('Wi-Fi in lab files', () => {
  it('round trips an access point and laptops of both models', () => {
    const lab: LabData = {
      name: 'wifi',
      devices: [
        { id: 1, kind: 'access_point', name: 'AP0', x: 0, y: 0, wireless: { ssid: 'lab-wifi', channel: 11, security: 'wpa2', passphrase: 'lab-secret-1' } },
        { id: 2, kind: 'laptop', name: 'Laptop0', x: 100, y: 0, ports: 1, config: { ip: '', mask: '', gateway: '', dns: '', dhcp: true }, wireless: { ssid: 'lab-wifi', channel: 6, security: 'open', passphrase: 'lab-secret-1' } },
        { id: 3, kind: 'laptop', name: 'Laptop1', x: 200, y: 0, ports: 2, config: { ip: '', mask: '', gateway: '', dns: '' }, wireless: { ssid: '', channel: 6, security: 'open', passphrase: '' } },
      ],
      links: [],
      notes: [],
      nextId: 4,
    };
    const result = parse(serialize(lab));
    expect(result.ok && result.lab).toEqual(lab);
  });

  it('opens an older laptop as Ethernet only', () => {
    const text = JSON.stringify({ format: 'hopwise-lab', version: 1, devices: [{ id: 1, kind: 'laptop', name: 'Laptop0', x: 0, y: 0 }], links: [] });
    const result = parse(text);
    const d = result.ok ? result.lab.devices[0] : undefined;
    expect(d?.ports).toBeUndefined();
    expect(d?.wireless).toBeUndefined();
  });

  it('repairs settings that make no sense', () => {
    const text = JSON.stringify({ format: 'hopwise-lab', version: 1, devices: [{ id: 1, kind: 'access_point', name: 'AP0', x: 0, y: 0, wireless: { ssid: 7, channel: 99, security: 'wep', passphrase: 5 } }, { id: 2, kind: 'laptop', name: 'L', x: 0, y: 0, ports: 9 }], links: [] });
    const result = parse(text);
    const ap = result.ok ? result.lab.devices[0].wireless : undefined;
    expect(ap).toEqual({ ssid: 'AP0', channel: 6, security: 'open', passphrase: '' });
    expect(result.ok && result.lab.devices[1].ports).toBeUndefined();
  });
});

describe('wireless routers in lab files', () => {
  it('round trips the network and the home settings', () => {
    const lab: LabData = {
      name: 'home',
      devices: [
        {
          id: 1,
          kind: 'wireless_router',
          name: 'HomeRouter0',
          x: 0,
          y: 0,
          wireless: { ssid: 'home-wifi', channel: 1, security: 'wpa2', passphrase: 'home-secret' },
          home: { address: '192.168.0.1', mask: '255.255.255.0', pool: { enabled: true, first: '192.168.0.100', size: 50 } },
        },
      ],
      links: [],
      notes: [],
      nextId: 3,
    };
    const result = parse(serialize(lab));
    expect(result.ok && result.lab).toEqual(lab);
  });

  it('gives a wireless router with no settings the usual home network', () => {
    const text = JSON.stringify({ format: 'hopwise-lab', version: 1, devices: [{ id: 1, kind: 'wireless_router', name: 'HomeRouter0', x: 0, y: 0 }], links: [] });
    const result = parse(text);
    const d = result.ok ? result.lab.devices[0] : undefined;
    expect(d?.home).toEqual({ address: '192.168.0.1', mask: '255.255.255.0', pool: { enabled: true, first: '192.168.0.100', size: 50 } });
    expect(d?.wireless?.ssid).toBe('HomeRouter0');
  });

  it('accepts the ports of a wireless router on a cable', () => {
    const text = JSON.stringify({
      format: 'hopwise-lab',
      version: 1,
      devices: [
        { id: 1, kind: 'wireless_router', name: 'H', x: 0, y: 0 },
        { id: 2, kind: 'pc', name: 'PC0', x: 0, y: 0 },
      ],
      links: [{ id: 3, a: { device: 2, port: 'eth0' }, b: { device: 1, port: 'lan1' }, cable: 'straight' }],
    });
    expect(parse(text).ok).toBe(true);
  });
});

describe('the Internet cloud in lab files', () => {
  it('round trips the range, the DHCP switch and the sites', () => {
    const lab: LabData = {
      name: 'net',
      devices: [{ id: 1, kind: 'cloud', name: 'Internet0', x: 0, y: 0, cloud: { range: '198.18.0.0/24', dhcp: false, sites: [{ name: 'a.example', ip: '192.0.2.5' }] } }],
      links: [],
      notes: [],
      nextId: 2,
    };
    const result = parse(serialize(lab));
    expect(result.ok && result.lab).toEqual(lab);
  });

  it('gives a cloud with no settings the usual range and two sites', () => {
    const text = JSON.stringify({ format: 'hopwise-lab', version: 1, devices: [{ id: 1, kind: 'cloud', name: 'Internet0', x: 0, y: 0 }], links: [] });
    const result = parse(text);
    const cloud = result.ok ? result.lab.devices[0].cloud : undefined;
    expect(cloud?.range).toBe('203.0.113.0/24');
    expect(cloud?.dhcp).toBe(true);
    expect(cloud?.sites.map((s) => s.name)).toEqual(['example.org', 'news.example']);
  });

  it('keeps at most 16 sites and drops the ones that are not a name and an address', () => {
    const sites = [{ name: 'x' }, 5, ...Array.from({ length: 30 }, (_, i) => ({ name: `s${i}.example`, ip: '192.0.2.1' }))];
    const text = JSON.stringify({ format: 'hopwise-lab', version: 1, devices: [{ id: 1, kind: 'cloud', name: 'I', x: 0, y: 0, cloud: { sites } }], links: [] });
    const result = parse(text);
    expect(result.ok && result.lab.devices[0].cloud?.sites.length).toBe(16);
  });
});

describe('VLANs in lab files', () => {
  const open = (sw: unknown, router?: unknown) => {
    const text = JSON.stringify({
      format: 'hopwise-lab', version: 1, links: [],
      devices: [{ id: 1, kind: 'switch', name: 'Switch0', x: 0, y: 0, switch: sw }, { id: 2, kind: 'router', name: 'R1', x: 0, y: 0, ports: 2, router: router ?? { interfaces: {}, routes: [], rip: { enabled: false, networks: [] } } }],
    });
    const result = parse(text);
    return result.ok ? result.lab.devices : [];
  };
  it('keeps VLANs and port settings, and drops what is not valid', () => {
    const [s] = open({
      shutdown: [],
      vlans: [{ id: 10, name: 'sales' }, { id: 1, name: 'x' }, { id: 9999, name: 'bad' }, { id: 10, name: 'again' }],
      ports: { 'fa0/1': { mode: 'access', vlan: 10, allowed: [] }, 'fa0/24': { mode: 'trunk', vlan: 1, allowed: [10, 20, 0] }, 'fa0/99': { mode: 'access', vlan: 5 }, 'fa0/2': { mode: 'hybrid', vlan: 5 } },
    });
    expect(s.switch?.vlans).toEqual([{ id: 10, name: 'sales' }]);
    expect(Object.keys(s.switch?.ports ?? {})).toEqual(['fa0/1', 'fa0/24']);
    expect(s.switch?.ports?.['fa0/24'].allowed).toEqual([10, 20]);
  });
  it('leaves a switch with nothing set without settings', () => {
    expect(open({ shutdown: [], vlans: [], ports: {} })[0].switch).toBeUndefined();
  });
  it('keeps sub-interfaces of a router port and drops those of a port it does not have', () => {
    const [, r] = open(undefined, {
      interfaces: {}, routes: [], rip: { enabled: false, networks: [] },
      subs: [{ port: 'g0/0.10', vlan: 10, ip: '192.168.10.1', mask: '255.255.255.0', up: true }, { port: 'g0/5.10', vlan: 10, ip: '', mask: '' }, { port: 'g0/0.10', vlan: 10, ip: '', mask: '' }],
    });
    expect(r.router?.subs).toEqual([{ port: 'g0/0.10', vlan: 10, ip: '192.168.10.1', mask: '255.255.255.0', up: true }]);
  });
});

describe('spanning tree in lab files', () => {
  const open = (stp: unknown) => {
    const text = JSON.stringify({ format: 'hopwise-lab', version: 1, links: [], devices: [{ id: 1, kind: 'switch', name: 'Switch0', x: 0, y: 0, switch: { shutdown: [], stp } }] });
    const result = parse(text);
    return result.ok ? result.lab.devices[0].switch?.stp : undefined;
  };
  it('keeps it when on, with the priority', () => {
    expect(open({ enabled: true, priority: 4096 })).toEqual({ enabled: true, priority: 4096 });
  });
  it('uses the default priority when the number is not a multiple of 4096', () => {
    expect(open({ enabled: true, priority: 100 })?.priority).toBe(32768);
  });
  it('leaves it out when off', () => {
    expect(open({ enabled: false, priority: 4096 })).toBeUndefined();
  });
});

describe('access lists and port forwards in lab files', () => {
  const open = (router: unknown, home?: unknown) => {
    const text = JSON.stringify({
      format: 'hopwise-lab', version: 1, links: [],
      devices: [
        { id: 1, kind: 'router', name: 'R1', x: 0, y: 0, ports: 2, router: { interfaces: {}, routes: [], rip: { enabled: false, networks: [] }, ...(router as object) } },
        { id: 2, kind: 'wireless_router', name: 'Home', x: 0, y: 0, home },
      ],
    });
    const result = parse(text);
    return result.ok ? result.lab.devices : [];
  };

  it('keep lists and where they are applied, and drop what is not valid', () => {
    const [r] = open({
      acls: [{ name: '101', kind: 'extended', rules: ['deny ip any any', 7] }, { name: 'bad name', kind: 'extended', rules: [] }, { name: 'X', kind: 'wide', rules: [] }, { name: '101', kind: 'standard', rules: [] }],
      aclBindings: [{ port: 'g0/0', inbound: '101', outbound: 'MISSING' }, { port: 'eth0', inbound: '101' }],
    });
    expect(r.router?.acls).toEqual([{ name: '101', kind: 'extended', rules: ['deny ip any any'] }]);
    expect(r.router?.aclBindings).toEqual([{ port: 'g0/0', inbound: '101', outbound: '' }]);
  });

  it('leave them out when there are none', () => {
    expect(open({})[0].router?.acls).toBeUndefined();
  });

  it('keep port forwards of a home router, once for each port', () => {
    const [, h] = open({}, { address: '192.168.0.1', mask: '255.255.255.0', pool: { enabled: true, first: '192.168.0.100', size: 20 }, forwards: [{ port: 8080, ip: '192.168.0.50', insidePort: 80 }, { port: 8080, ip: '192.168.0.51', insidePort: 80 }, { port: 0, ip: 'x', insidePort: 1 }] });
    expect(h.home?.forwards).toEqual([{ port: 8080, ip: '192.168.0.50', insidePort: 80 }]);
  });
});

describe('cable settings in lab files', () => {
  const open = (extra: object) => {
    const text = JSON.stringify({
      format: 'hopwise-lab', version: 1,
      devices: [{ id: 1, kind: 'pc', name: 'PC0', x: 0, y: 0 }, { id: 2, kind: 'switch', name: 'Switch0', x: 0, y: 0 }],
      links: [{ id: 3, a: { device: 1, port: 'eth0' }, b: { device: 2, port: 'fa0/1' }, cable: 'straight', ...extra }],
    });
    const result = parse(text);
    return result.ok ? result.lab.links[0] : undefined;
  };
  it('keep loss and delay', () => {
    expect(open({ loss: 30, delay: 40 })).toMatchObject({ loss: 30, delay: 40 });
  });
  it('drop values that are out of range', () => {
    const link = open({ loss: 101, delay: 5000 });
    expect(link?.loss).toBeUndefined();
    expect(link?.delay).toBeUndefined();
  });
});

describe('floor plans in lab files', () => {
  const base = (physical: unknown) =>
    JSON.stringify({
      format: 'hopwise-lab',
      version: 1,
      name: 't',
      devices: [
        { id: 1, kind: 'pc', name: 'PC0', x: 0, y: 0 },
        { id: 2, kind: 'switch', name: 'Switch0', x: 10, y: 0 },
      ],
      links: [{ id: 3, a: { device: 1, port: 'eth0' }, b: { device: 2, port: 'fa0/1' }, cable: 'straight' }],
      notes: [],
      nextId: 6,
      physical,
    });
  const open = (physical: unknown) => {
    const result = parse(base(physical));
    return result.ok ? result.lab.physical : undefined;
  };

  it('are kept when the lab is saved and opened again', () => {
    const physical = { rooms: [{ id: 4, name: 'Lab', x: 0, y: 0, w: 20, h: 10 }], places: { '1': { x: 2, y: 3 } }, routes: { '3': [{ x: 5, y: 5 }] }, racks: [{ id: 5, name: 'Rack 1', x: 8, y: 8, units: 24 }], mounts: { '2': { rack: 5, unit: 4 } } };
    const first = parse(base(physical));
    expect(first.ok && first.lab.physical).toEqual(physical);
    const again = first.ok ? parse(serialize(first.lab)) : first;
    expect(again.ok && again.lab.physical).toEqual(physical);
  });

  it('leave out places and routes for devices and cables that are not in the lab', () => {
    const plan = open({ rooms: [], places: { '1': { x: 1, y: 1 }, '9': { x: 2, y: 2 } }, routes: { '3': [{ x: 1, y: 1 }], '8': [{ x: 1, y: 1 }] } });
    expect(Object.keys(plan?.places ?? {})).toEqual(['1']);
    expect(Object.keys(plan?.routes ?? {})).toEqual(['3']);
  });

  it('drop rooms and points that are not numbers or are far outside the plan', () => {
    const plan = open({
      rooms: [{ id: 4, name: 'Ok', x: 0, y: 0, w: 5, h: 5 }, { id: 5, name: 'Bad', x: 0, y: 0, w: 0, h: 5 }, { id: 6, name: 'Far', x: 99999, y: 0, w: 5, h: 5 }, { id: 7, name: 'Text', x: 'a', y: 0, w: 5, h: 5 }],
      places: { '1': { x: 'a', y: 1 }, '2': { x: 6000, y: 1 } },
      routes: { '3': [{ x: 1, y: 1 }, { x: 'z', y: 2 }] },
    });
    expect(plan?.rooms.map((r) => r.name)).toEqual(['Ok']);
    expect(plan?.places).toEqual({});
    expect(plan?.routes['3']).toEqual([{ x: 1, y: 1 }]);
  });

  it('read racks and mounts, and drop a mount that does not fit', () => {
    const plan = open({
      rooms: [],
      places: { '1': { x: 1, y: 1 } },
      routes: {},
      racks: [{ id: 5, name: 'Rack 1', x: 8, y: 8, units: 12 }, { id: 6, name: 'Odd', x: 0, y: 0, units: 10 }],
      mounts: { '1': { rack: 5, unit: 1 }, '2': { rack: 5, unit: 1 }, '9': { rack: 5, unit: 2 } },
    });
    expect(plan?.racks.map((r) => r.name)).toEqual(['Rack 1']);
    expect(plan?.mounts).toEqual({ '1': { rack: 5, unit: 1 } });
    // A mounted device has no place of its own.
    expect(plan?.places).toEqual({});
  });

  it('are absent from a lab that never used the Physical view', () => {
    const result = parse(base(undefined));
    expect(result.ok && result.lab.physical).toBeUndefined();
  });
});
