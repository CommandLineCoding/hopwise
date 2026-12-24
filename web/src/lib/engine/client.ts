import type { FromWorker, Reply, ToWorker, Update } from './protocol';

export class EngineError extends Error {}

/** The page's end of the conversation with the engine worker. */
export class EngineClient {
  private worker: Worker;
  private nextId = 1;
  private waiting = new Map<number, (reply: Reply) => void>();
  private updateListeners = new Set<(update: Update) => void>();
  private crashListeners = new Set<(message: string) => void>();
  private started = false;
  private stopped = false;
  readonly ready: Promise<void>;

  constructor() {
    this.worker = new Worker(new URL('./worker.ts', import.meta.url), { type: 'module' });
    this.ready = new Promise((resolve, reject) => {
      this.worker.onmessage = (event: MessageEvent<FromWorker>) => {
        const message = event.data;
        if (message.kind === 'ready') {
          this.started = true;
          resolve();
        } else if (message.kind === 'error') reject(new EngineError(message.message));
        else if (message.kind === 'crashed') this.crash(message.message);
        else if (message.kind === 'reply') {
          const done = this.waiting.get(message.id);
          this.waiting.delete(message.id);
          done?.(JSON.parse(message.json) as Reply);
        } else if (message.kind === 'update') {
          const update = JSON.parse(message.json) as Update;
          for (const listener of this.updateListeners) listener(update);
        }
      };
      this.worker.onerror = (event) => {
        if (this.started) this.crash(event.message || 'The engine stopped.');
        else reject(new EngineError(event.message || 'The engine could not start.'));
      };
    });
  }

  /** The engine stopped after it had started. Every call that is waiting is answered, and listeners are told once. */
  private crash(message: string) {
    if (this.stopped) return;
    this.stop();
    for (const done of this.waiting.values()) done({ ok: false, error: 'The engine stopped.' });
    this.waiting.clear();
    for (const listener of this.crashListeners) listener(message);
  }

  /** Calls `listener` once if the engine stops by itself. */
  onCrash(listener: (message: string) => void): () => void {
    this.crashListeners.add(listener);
    return () => this.crashListeners.delete(listener);
  }

  /** Ends the worker. The client cannot be used afterwards. */
  stop() {
    this.stopped = true;
    this.worker.terminate();
  }

  onUpdate(listener: (update: Update) => void): () => void {
    this.updateListeners.add(listener);
    return () => this.updateListeners.delete(listener);
  }

  /** Sends one command and resolves with the reply. Rejects with the engine's message when it refuses. */
  async call<T extends Record<string, unknown> = Record<string, unknown>>(command: Record<string, unknown>): Promise<T> {
    await this.ready;
    if (this.stopped) throw new EngineError('The engine stopped.');
    const id = this.nextId++;
    const reply = await new Promise<Reply>((resolve) => {
      this.waiting.set(id, resolve);
      this.send({ kind: 'command', id, json: JSON.stringify(command) });
    });
    if (!reply.ok) throw new EngineError(reply.error);
    return reply as unknown as T;
  }

  setSpeed(slow: number) {
    this.send({ kind: 'speed', slow });
  }

  setPaused(value: boolean) {
    this.send({ kind: 'paused', value });
  }

  private send(message: ToWorker) {
    this.worker.postMessage(message);
  }
}
