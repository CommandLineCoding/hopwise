import type { FromWorker, Reply, ToWorker, Update } from './protocol';

export class EngineError extends Error {}

/** The page's end of the conversation with the engine worker. */
export class EngineClient {
  private worker: Worker;
  private nextId = 1;
  private waiting = new Map<number, (reply: Reply) => void>();
  private updateListeners = new Set<(update: Update) => void>();
  readonly ready: Promise<void>;

  constructor() {
    this.worker = new Worker(new URL('./worker.ts', import.meta.url), { type: 'module' });
    this.ready = new Promise((resolve, reject) => {
      this.worker.onmessage = (event: MessageEvent<FromWorker>) => {
        const message = event.data;
        if (message.kind === 'ready') resolve();
        else if (message.kind === 'error') reject(new EngineError(message.message));
        else if (message.kind === 'reply') {
          const done = this.waiting.get(message.id);
          this.waiting.delete(message.id);
          done?.(JSON.parse(message.json) as Reply);
        } else if (message.kind === 'update') {
          const update = JSON.parse(message.json) as Update;
          for (const listener of this.updateListeners) listener(update);
        }
      };
      this.worker.onerror = (event) => reject(new EngineError(event.message || 'The engine could not start.'));
    });
  }

  onUpdate(listener: (update: Update) => void): () => void {
    this.updateListeners.add(listener);
    return () => this.updateListeners.delete(listener);
  }

  /** Sends one command and resolves with the reply. Rejects with the engine's message when it refuses. */
  async call<T extends Record<string, unknown> = Record<string, unknown>>(command: Record<string, unknown>): Promise<T> {
    await this.ready;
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
