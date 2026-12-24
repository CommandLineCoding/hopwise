<script lang="ts">
  import { FitAddon } from '@xterm/addon-fit';
  import { Terminal } from '@xterm/xterm';
  import '@xterm/xterm/css/xterm.css';
  import { onMount } from 'svelte';
  import { settings } from '../lib/settings.svelte';
  import { ws } from '../lib/app';
  import { sim } from '../lib/sim.svelte';
  import { tabComplete } from '../lib/tabcomplete';

  let { id, cli = false }: { id: number; cli?: boolean } = $props();

  /** A prompt ends in $, # or > followed by a space. Until one arrives a command is still running. */
  const PROMPT = /[$#>] $/;

  let host: HTMLDivElement;
  let term: Terminal | undefined;
  let fit: FitAddon | undefined;

  function theme() {
    const css = getComputedStyle(document.documentElement);
    const get = (name: string) => css.getPropertyValue(name).trim();
    return {
      background: get('--term-bg'),
      foreground: get('--text'),
      cursor: get('--accent'),
      cursorAccent: get('--term-bg'),
      selectionBackground: get('--surface-3'),
      selectionForeground: get('--text'),
    };
  }

  onMount(() => {
    const terminal = new Terminal({
      fontFamily: '"JetBrains Mono", ui-monospace, Menlo, Consolas, monospace',
      fontSize: settings.termSize,
      lineHeight: 1.35,
      cursorBlink: false,
      cursorStyle: 'block',
      convertEol: false,
      scrollback: 2000,
      theme: theme(),
      allowProposedApi: false,
    });
    const addon = new FitAddon();
    terminal.loadAddon(addon);
    terminal.open(host);
    term = terminal;
    fit = addon;
    addon.fit();

    let line = '';
    let busy = false;
    /** After ? shows help, the line that was being typed is put back, as on a real router. */
    let restore: string | null = null;
    const history: string[] = [];
    let cursor = -1;

    const output = (text: string) => {
      terminal.write(text);
      busy = !PROMPT.test(text);
      if (!busy && restore !== null) {
        line = restore;
        terminal.write(restore);
        restore = null;
      }
    };

    let unwatch = () => {};
    let alive = true;
    void sim.openTerminal(id).then(() => {
      if (!alive) return;
      const existing = sim.terminalText(id);
      terminal.write(existing);
      busy = !PROMPT.test(existing);
      // Listen only now, so the prompt that openTerminal added is not written twice.
      unwatch = sim.watchTerminal(id, output);
    });

    const replaceLine = (next: string) => {
      terminal.write('\b \b'.repeat(line.length));
      line = next;
      terminal.write(line);
    };

    const submit = () => {
      terminal.write('\r\n');
      const typed = line;
      line = '';
      cursor = -1;
      if (typed.trim() && history[history.length - 1] !== typed) history.push(typed);
      busy = true;
      void sim.terminalInput(id, typed).catch(() => {
        busy = false;
      });
    };

    let lastTab = '';
    const complete = () => {
      const asked = line;
      busy = true;
      void sim
        .complete(id, asked)
        .then(async (options) => {
          if (line !== asked) return;
          const result = tabComplete(asked, options);
          if (result.line !== asked) replaceLine(result.line);
          else if (result.list.length > 1 && lastTab === asked) {
            // A second Tab with nothing to fill in lists the words, and the prompt and the line come back under them.
            const prompt = await sim.promptOf(id);
            terminal.write(`\r\n${result.list.join('  ')}\r\n${prompt}${line}`);
          }
          lastTab = asked;
        })
        .catch(() => undefined)
        .finally(() => {
          busy = false;
        });
    };

    const data = terminal.onData((chunk) => {
      for (let i = 0; i < chunk.length; i++) {
        const ch = chunk[i];
        if (ch === '\x03') {
          line = '';
          void sim.interrupt(id);
          continue;
        }
        if (busy) continue;
        if (ch === '?' && cli) {
          terminal.write('?\r\n');
          restore = line;
          busy = true;
          void sim.terminalInput(id, line + '?').catch(() => {
            busy = false;
          });
          line = '';
          continue;
        }
        if (ch === '\r') submit();
        else if (ch === '\x7f' || ch === '\b') {
          if (line.length > 0) {
            line = line.slice(0, -1);
            terminal.write('\b \b');
          }
        } else if (ch === '\t') complete();
        else if (ch === '\x1b' && chunk[i + 1] === '[') {
          const key = chunk[i + 2];
          i += 2;
          if (key === 'A' && history.length > 0) {
            cursor = cursor < 0 ? history.length - 1 : Math.max(0, cursor - 1);
            replaceLine(history[cursor]);
          } else if (key === 'B' && cursor >= 0) {
            cursor += 1;
            replaceLine(cursor >= history.length ? '' : history[cursor]);
            if (cursor >= history.length) cursor = -1;
          }
        } else if (ch >= ' ' && ch !== '\x7f') {
          line += ch;
          terminal.write(ch);
        }
      }
    });

    const resize = new ResizeObserver(() => addon.fit());
    resize.observe(host);
    terminal.focus();

    return () => {
      alive = false;
      resize.disconnect();
      data.dispose();
      unwatch();
      terminal.dispose();
    };
  });

  $effect(() => {
    const size = settings.termSize;
    if (term) {
      term.options.fontSize = size;
      fit?.fit();
    }
  });

  $effect(() => {
    void settings.theme;
    if (term) setTimeout(() => term && (term.options.theme = theme()), 0);
  });
</script>

<div class="terminal" bind:this={host} aria-label="Terminal"></div>
{#if cli && ws.lab.device(id)?.kind === 'switch'}
  <p class="help">Switch commands are a subset of Cisco IOS. Type ? after any word to see what can come next.</p>
{:else if cli}
  <p class="help">Commands in the style of Cisco IOS. Press ? for the commands you can type, and Tab to finish a word.</p>
{:else}
  <p class="help">Linux-style commands such as ip, ping, traceroute, nslookup, curl and dhclient. Type help for the list.</p>
{/if}

<style>
  .terminal {
    height: 376px;
    padding: 8px 0 8px 10px;
    border: 1px solid var(--border);
    border-radius: var(--radius-card);
    background: var(--term-bg);
    overflow: hidden;
  }
  .help {
    margin-top: 10px;
    font-size: 12.5px;
    color: var(--text-2);
  }
  .terminal :global(.xterm-viewport) {
    background: transparent !important;
  }
</style>
