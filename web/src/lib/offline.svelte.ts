/**
 * The copy of Hopwise that the browser keeps for working offline. A new version is downloaded in the
 * background and waits, so a page that is open keeps working with the files it started with. The person
 * chooses when to reload into the new one.
 */
class Offline {
  /** A newer version is downloaded and waiting. */
  updateReady = $state(false);
  private waiting: ServiceWorker | null = null;
  private applying = false;

  /** Starts the offline copy. `firstTime` runs once, the first time the copy is complete on this browser. */
  register(firstTime: () => void) {
    if (!import.meta.env.PROD || !('serviceWorker' in navigator)) return;
    const first = !navigator.serviceWorker.controller;
    navigator.serviceWorker.addEventListener('controllerchange', () => {
      // The first worker takes over a page that has none. Only a version that was asked for reloads the page.
      if (this.applying) location.reload();
    });
    navigator.serviceWorker
      .register('/sw.js')
      .then((registration) => {
        if (registration.waiting && navigator.serviceWorker.controller) this.found(registration.waiting);
        registration.addEventListener('updatefound', () => {
          const worker = registration.installing;
          worker?.addEventListener('statechange', () => {
            if (worker.state === 'installed' && navigator.serviceWorker.controller) this.found(worker);
          });
        });
        return navigator.serviceWorker.ready;
      })
      .then((registration) => {
        let seen = false;
        try {
          seen = localStorage.getItem('hopwise:offline') === '1';
          localStorage.setItem('hopwise:offline', '1');
        } catch {
          // Without storage the message just shows each time.
        }
        if (first && !seen) firstTime();
        // The pictures of the guide are stored after the app is, when nothing else is waiting.
        const warm = () => registration.active?.postMessage('warm');
        if ('requestIdleCallback' in window) window.requestIdleCallback(warm, { timeout: 10000 });
        else setTimeout(warm, 3000);
      })
      .catch(() => undefined);
  }

  private found(worker: ServiceWorker) {
    this.waiting = worker;
    this.updateReady = true;
  }

  /** Switches to the new version and reloads the page. */
  apply() {
    if (!this.waiting) return;
    this.applying = true;
    this.waiting.postMessage('skip');
  }

  dismiss() {
    this.updateReady = false;
  }
}

export const offline = new Offline();
