/// <reference lib="webworker" />
// Runs the simulation. The page sends commands, and this file moves the
// simulated clock on a timer and posts back whatever happened.

import init, { Sim } from '../../engine/hopwise_engine.js';
import wasmUrl from '../../engine/hopwise_engine_bg.wasm?url';
import type { FromWorker, ToWorker } from './protocol';

const TICK_MS = 16;
/** When nothing is moving the page still wants a clock update now and then. */
const IDLE_POST_MS = 250;
/** Longest wall-clock step, so a tab that was in the background does not fast-forward for seconds. */
const MAX_STEP_MS = 1000;

let sim: Sim | null = null;
let timer: ReturnType<typeof setInterval> | undefined;
let slow = 500;
let paused = false;
let last = performance.now();
let lastPost = 0;

const post = (message: FromWorker) => self.postMessage(message);

function isQuiet(json: string): boolean {
  // Every update starts with the time. An update with nothing in it ends like this.
  return json.includes('"events":[],"terminal":[],"pdus":null,"busy":false}');
}

/** A panic in the engine is a trap in WebAssembly, and the module cannot be used after it. Tell the page and stop. */
function crash(error: unknown) {
  sim = null;
  clearInterval(timer);
  post({ kind: 'crashed', message: error instanceof Error ? error.message : String(error) });
}

function tick() {
  const now = performance.now();
  const step = Math.min(now - last, MAX_STEP_MS);
  last = now;
  if (!sim || paused) return;
  try {
    const json = sim.advance(step, slow);
    if (!isQuiet(json) || now - lastPost >= IDLE_POST_MS) {
      lastPost = now;
      post({ kind: 'update', json });
    }
  } catch (error) {
    crash(error);
  }
}

self.onmessage = (event: MessageEvent<ToWorker>) => {
  const message = event.data;
  if (message.kind === 'speed') {
    slow = message.slow;
  } else if (message.kind === 'paused') {
    paused = message.value;
    last = performance.now();
  } else if (message.kind === 'command' && sim) {
    try {
      const json = sim.command(message.json);
      // A command can produce output at once, for example a terminal line.
      const update = sim.update();
      if (!isQuiet(update)) post({ kind: 'update', json: update });
      post({ kind: 'reply', id: message.id, json });
    } catch (error) {
      crash(error);
    }
  }
};

async function start() {
  try {
    await init({ module_or_path: wasmUrl });
    sim = new Sim();
    last = performance.now();
    timer = setInterval(tick, TICK_MS);
    post({ kind: 'ready' });
  } catch (error) {
    post({ kind: 'error', message: error instanceof Error ? error.message : String(error) });
  }
}

void start();
