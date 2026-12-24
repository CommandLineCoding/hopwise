import { withLeases } from './addressing';
import { prefixFromMask } from './cidr';
import { mountOf } from './physical';
import { diagnose } from './diagnose';
import { sim } from './sim.svelte';
import type { LabStore } from './lab.svelte';
import type { Progress } from './storage';
import type { Guide, GuideCheck, LabDevice } from './types';

export interface CheckResult {
  ok: boolean;
  /** Why it failed, in words for the student. */
  detail: string;
}

const key = (step: number, check: number) => `${step}.${check}`;

/** Runs the checks of a guided lab, and keeps what they found. */
export class GuidedStore {
  results = $state<Record<string, CheckResult>>({});
  running = $state(false);
  /** Set once the checks have run at least once for this lab. */
  checked = $state(false);
  /** Steps with no checks are ticked by hand. */
  ticked = $state<number[]>([]);
  /** The step whose failures are shown in red, because Check my work was pressed on it. */
  revealed = $state<number | null>(null);
  /** How much help was asked for on a step: 1 a hint, 2 what fails, 3 the answer. It starts again on the next step. */
  help = $state<{ step: number; level: number }>({ step: -1, level: 0 });

  helpLevel(step: number): number {
    return this.help.step === step ? this.help.level : 0;
  }

  /** The next bit of help for a step. The answer is the third, and only a step that has one goes that far. */
  moreHelp(guide: Guide, step: number) {
    const top = guide.steps[step]?.answer ? 3 : 2;
    this.help = { step, level: Math.min(top, this.helpLevel(step) + 1) };
  }

  /** Ping checks that passed before the page was closed. They count until a ping is sent again. */
  carried = $state<string[]>([]);

  /** Starts a lab, empty or with what the student had done in it before. */
  begin(progress?: Progress) {
    this.results = {};
    this.checked = false;
    this.ticked = progress ? [...progress.ticked] : [];
    this.carried = progress ? [...progress.pinged] : [];
    this.revealed = null;
    this.help = { step: -1, level: 0 };
    this.pingKeys = new Set();
    sim.echoLog = [];
  }

  /** What is worth keeping for the next visit. It goes with the local copy of the lab and not in the file. */
  progress(): Progress | undefined {
    const pinged = [...this.carried];
    for (const [k, r] of Object.entries(this.results)) if (r.ok && this.pingKeys.has(k) && !pinged.includes(k)) pinged.push(k);
    return this.ticked.length > 0 || pinged.length > 0 ? { ticked: [...this.ticked], pinged } : undefined;
  }

  /** Keys of the checks that are pings, for the lab that ran last. */
  private pingKeys = new Set<string>();

  result(step: number, check: number): CheckResult | undefined {
    return this.results[key(step, check)];
  }

  stepDone(guide: Guide, step: number): boolean {
    const s = guide.steps[step];
    if (!s) return false;
    if (s.checks.length === 0) return this.ticked.includes(step);
    return s.checks.every((_, i) => this.results[key(step, i)]?.ok === true);
  }

  /** The first step that is not done, or the number of steps when all are. */
  current(guide: Guide): number {
    const i = guide.steps.findIndex((_, n) => !this.stepDone(guide, n));
    return i === -1 ? guide.steps.length : i;
  }

  done(guide: Guide): number {
    return guide.steps.filter((_, n) => this.stepDone(guide, n)).length;
  }

  toggleTick(step: number) {
    this.ticked = this.ticked.includes(step) ? this.ticked.filter((s) => s !== step) : [...this.ticked, step];
  }

  /** A failure is red only after the student asked for a check of that step. */
  showFailure(step: number): boolean {
    return this.revealed === step;
  }

  /** Check my work: run every check, and show what fails on the step that is current. */
  async press(lab: LabStore) {
    await this.run(lab, true);
    if (lab.guide) this.revealed = this.current(lab.guide);
  }

  /**
   * Runs the checks. A check that types commands at a device runs on a copy of the network, which costs more than
   * reading the lab, so while the guide is only watching it runs for the step that is current. Check my work and
   * the report run every check.
   */
  async run(lab: LabStore, all = true) {
    const guide = lab.guide;
    if (!guide || this.running) return;
    this.running = true;
    try {
      const next: Record<string, CheckResult> = {};
      const now = all ? -1 : this.current(guide);
      for (const [s, step] of guide.steps.entries()) {
        for (const [c, check] of step.checks.entries()) {
          const k = key(s, c);
          if (!all && check.kind === 'command' && s !== now && this.results[k]) {
            next[k] = this.results[k];
            continue;
          }
          let result = await evaluate(lab, check);
          if (check.kind === 'ping') {
            this.pingKeys.add(k);
            if (result.ok) this.carried = this.carried.filter((x) => x !== k);
            else if (this.carried.includes(k)) result = { ok: true, detail: '' };
          }
          next[k] = result;
        }
      }
      this.results = next;
      this.checked = true;
    } finally {
      this.running = false;
    }
  }
}

function named(lab: LabStore, name: string): LabDevice | undefined {
  const wanted = name.trim().toLowerCase();
  return lab.devices.find((d) => d.name.toLowerCase() === wanted);
}

const missing = (name: string): CheckResult => ({ ok: false, detail: `There is no device named ${name}.` });

export async function evaluate(lab: LabStore, check: GuideCheck): Promise<CheckResult> {
  const fail = (detail?: string): CheckResult => ({ ok: false, detail: detail ?? check.hint ?? '' });
  const pass: CheckResult = { ok: true, detail: '' };
  switch (check.kind) {
    case 'devices':
      return lab.devices.filter((d) => d.kind === check.deviceKind).length >= check.min ? pass : fail();
    case 'cabled': {
      const a = named(lab, check.a);
      const b = named(lab, check.b);
      if (!a) return missing(check.a);
      if (!b) return missing(check.b);
      return lab.links.some((l) => (l.a.device === a.id && l.b.device === b.id) || (l.a.device === b.id && l.b.device === a.id)) ? pass : fail();
    }
    case 'address': {
      const d = named(lab, check.device);
      if (!d) return missing(check.device);
      const devices = withLeases(lab.devices, (id) => sim.pcSnapshot(id));
      const current = devices.find((x) => x.id === d.id);
      if (current?.config) {
        const prefix = prefixFromMask(current.config.mask);
        const okPrefix = check.prefix === undefined || prefix === check.prefix;
        return current.config.ip === check.ip && okPrefix ? pass : fail();
      }
      if (current?.router) {
        for (const i of Object.values(current.router.interfaces)) {
          if (i.ip === check.ip && (check.prefix === undefined || prefixFromMask(i.mask) === check.prefix)) return pass;
        }
      }
      return fail();
    }
    case 'service': {
      const d = named(lab, check.device);
      if (!d) return missing(check.device);
      const s = d.services;
      const on = check.service === 'email' ? s?.email.enabled : s?.[check.service].enabled;
      return on ? pass : fail();
    }
    case 'mode':
      return sim.mode === check.mode ? pass : fail();
    case 'ping': {
      const from = named(lab, check.from);
      if (!from) return missing(check.from);
      const target = named(lab, check.to);
      const fromIps = addressesOf(lab, from);
      const toIps = target ? addressesOf(lab, target) : [check.to];
      // The last time an echo of each kind went between the two, as a position in the log.
      const last = (kind: string, a: string[], b: string[]) => {
        let at = -1;
        sim.echoLog.forEach((e, i) => {
          if (a.some((x) => b.some((y) => e === `${kind}|${x}|${y}`))) at = i;
        });
        return at;
      };
      const request = last('req', fromIps, toIps);
      const reply = last('rep', toIps, fromIps);
      const send = `Send a ping from ${check.from} to ${check.to}.`;
      if (check.fail !== true) {
        if (reply >= 0) return pass;
        return fail(request >= 0 ? (check.hint ?? explainPing(lab, check.from, check.to)) : send);
      }
      if (request < 0) return fail(send);
      if (reply > request) return fail(check.hint);
      return (await stillFails(from, toIps[0])) ? pass : fail(check.hint);
    }
    case 'capture': {
      const a = named(lab, check.a);
      const b = named(lab, check.b);
      if (!a) return missing(check.a);
      if (!b) return missing(check.b);
      const link = lab.links.find((l) => (l.a.device === a.id && l.b.device === b.id) || (l.a.device === b.id && l.b.device === a.id));
      if (!link) return fail(`There is no cable between ${check.a} and ${check.b}.`);
      const captured = (sim.captureRows[link.id]?.length ?? 0) > 0 || sim.captureLinks.includes(link.id);
      return captured ? pass : fail();
    }
    case 'mail': {
      const d = named(lab, check.device);
      if (!d) return missing(check.device);
      const result = sim.mail[d.id]?.result;
      return result && result.ok && result.action === check.action ? pass : fail();
    }
    case 'mounted': {
      const d = named(lab, check.device);
      if (!d) return missing(check.device);
      return !!mountOf(lab.physical, d.id) !== (check.absent === true) ? pass : fail();
    }
    case 'command': {
      const d = named(lab, check.device);
      if (!d) return missing(check.device);
      let out = '';
      try {
        out = await sim.probe(d.id, check.lines);
      } catch (error) {
        return fail(error instanceof Error ? error.message : String(error));
      }
      const found = out.toLowerCase().includes(check.expect.toLowerCase());
      if (found !== (check.absent === true)) return pass;
      return fail(check.hint ?? explain(lab, check, out));
    }
  }
}

/** Every address a device answers on. */
function addressesOf(lab: LabStore, d: LabDevice): string[] {
  const devices = withLeases(lab.devices, (id) => sim.pcSnapshot(id));
  const now = devices.find((x) => x.id === d.id) ?? d;
  const out: string[] = [];
  if (now.config?.ip) out.push(now.config.ip);
  for (const i of Object.values(now.router?.interfaces ?? {})) if (i.ip) out.push(i.ip);
  for (const s of now.router?.subs ?? []) if (s.ip) out.push(s.ip);
  if (now.home?.address) out.push(now.home.address);
  return out;
}

/** True when a ping from the device to the address still gets no answer. */
async function stillFails(from: LabDevice, to: string): Promise<boolean> {
  try {
    const out = await sim.probe(from.id, [`ping -c 1 ${to}`]);
    return !out.includes('1 received');
  } catch {
    return true;
  }
}

function explainPing(lab: LabStore, from: string, to: string): string {
  const target = named(lab, to);
  if (target) {
    const found = diagnose(lab, { id: 0, status: 'failed', source: from, destination: target.name, type: 'ICMP', fired_us: 0 }, sim.linkUp, (id) => sim.pcSnapshot(id));
    if (found) return found.body;
  }
  return `${from} sent a ping and got no answer from ${to}.`;
}

/** When a ping fails with no hint written for it, say what the usual mistakes check finds. */
function explain(lab: LabStore, check: Extract<GuideCheck, { kind: 'command' }>, out: string): string {
  const ping = check.lines[0]?.match(/^ping(?: -c \d+)? (\S+)$/);
  if (ping) {
    const target = lab.devices.find((d) => d.name.toLowerCase() === ping[1].toLowerCase() || d.config?.ip === ping[1]);
    if (target) {
      const found = diagnose(lab, { id: 0, status: 'failed', source: check.device, destination: target.name, type: 'ICMP', fired_us: 0 }, sim.linkUp, (id) => sim.pcSnapshot(id));
      if (found) return found.body;
    }
  }
  const last = out.trim().split(/\r?\n/).filter(Boolean).at(-1);
  return last ? `The terminal printed: ${last}` : '';
}

export const guided = new GuidedStore();
