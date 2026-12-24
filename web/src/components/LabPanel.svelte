<script lang="ts">
  import { untrack } from 'svelte';
  import { ws } from '../lib/app';
  import { markFinished } from '../lib/finished';
  import { guided } from '../lib/guided.svelte';
  import { tasksFor } from '../lib/library';
  import { sim } from '../lib/sim.svelte';
  import { ui } from '../lib/ui.svelte';
  import Icon from './Icon.svelte';

  const guide = $derived(ws.lab.guide);
  const tab = $derived(ui.labPanel === 'notes' || !guide ? 'notes' : 'guide');
  const tasks = $derived(guide ? guide.steps.map((s) => s.text) : tasksFor(ws.lab.name));
  const current = $derived(guide ? guided.current(guide) : 0);
  const done = $derived(guide ? guided.done(guide) : 0);
  const total = $derived(guide?.steps.length ?? 0);
  const step = $derived(guide && current < total ? guide.steps[current] : null);

  let notes = $state('');
  let seen = '';
  $effect(() => {
    const now = `${ws.lab.name}:${ws.lab.labNotes}`;
    if (now === seen) return;
    seen = now;
    notes = ws.lab.labNotes;
  });

  function saveNotes() {
    if (notes === ws.lab.labNotes) return;
    ws.lab.checkpoint();
    ws.lab.labNotes = notes.slice(0, 5000);
  }

  // Check again a moment after the lab changes, and every few seconds while the guide is showing,
  // because an address from DHCP or a route from RIP appears without anyone touching the lab.
  $effect(() => {
    if (!guide || tab !== 'guide') return;
    void JSON.stringify([ws.lab.devices, ws.lab.links, sim.mode]);
    const watch = () => {
      if (!document.hidden) void untrack(() => guided.run(ws.lab, false));
    };
    const soon = setTimeout(watch, 700);
    const every = setInterval(watch, 4000);
    return () => {
      clearTimeout(soon);
      clearInterval(every);
    };
  });

  // A lab with every step done is remembered as finished, and the library marks it.
  $effect(() => {
    if (guide && total > 0 && done === total) untrack(() => markFinished(ws.lab.name));
  });

  // A red mark is for the step the student asked about. It goes when another step becomes current.
  $effect(() => {
    const now = current;
    untrack(() => {
      if (guided.revealed !== null && guided.revealed !== now) guided.revealed = null;
    });
  });

  const checks = $derived(step ? step.checks.map((c, i) => ({ check: c, result: guided.result(current, i) })) : []);
  const passed = $derived(checks.filter((c) => c.result?.ok).length);
  const level = $derived(guided.helpLevel(current));
  const firstFailing = $derived(checks.find((c) => !c.result?.ok));
</script>

{#if ui.labPanel && ui.labFolded}
  <aside class="strip island" aria-label={tab === 'guide' ? 'Guided lab, folded' : 'Lab notes, folded'}>
    <button class="close" onclick={() => (ui.labFolded = false)} aria-label="Show the panel">+</button>
    <span class="vertical">{guide && tab === 'guide' ? `${guide.title}: step ${Math.min(current + 1, total)} of ${total}` : 'Lab notes'}</span>
  </aside>
{:else if ui.labPanel}
  <aside class="lab island" aria-label={tab === 'guide' ? 'Guided lab' : 'Lab notes'}>
    <div class="top">
      {#if guide}
        <div class="seg tabs" role="tablist">
          <button role="tab" aria-selected={tab === 'guide'} onclick={() => (ui.labPanel = 'guide')}>Guide</button>
          <button role="tab" aria-selected={tab === 'notes'} onclick={() => (ui.labPanel = 'notes')}>Notes</button>
        </div>
      {/if}
      <button class="close fold" onclick={() => (ui.labFolded = !ui.labFolded)} aria-expanded={!ui.labFolded} aria-label={ui.labFolded ? 'Show the panel' : 'Fold the panel'}>{ui.labFolded ? '+' : '-'}</button>
      <button class="close" onclick={() => (ui.labPanel = null)} aria-label="Close panel"><Icon name="close" /></button>
    </div>

    {#if tab === 'guide' && guide}
      <p class="eyebrow">Guided lab</p>
      <h2>{guide.title}</h2>
      <div class="bar" role="progressbar" aria-valuemin="0" aria-valuemax={total} aria-valuenow={done} aria-label="Steps done"><span style:width="{total ? (done / total) * 100 : 0}%"></span></div>
      <p class="count">{current < total ? `Step ${current + 1} of ${total}` : `All ${total} steps done`}</p>
      <ol class="steps">
        {#each guide.steps as s, i (i)}
          <li class={{ done: guided.stepDone(guide, i), now: i === current }}>
            <span class="mark" aria-hidden="true">{#if guided.stepDone(guide, i)}<svg viewBox="0 0 12 12" width="12" height="12"><path d="M2.5 6.2l2.4 2.4 4.6-5" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" /></svg>{:else}{i + 1}{/if}</span>
            <span class="text" title={i === current ? undefined : s.text}><span class="sr">{guided.stepDone(guide, i) ? 'Done: ' : i === current ? 'Now: ' : ''}</span>{s.text}</span>
            {#if s.checks.length === 0}
              <button type="button" class="tick" onclick={() => guided.toggleTick(i)}>{guided.stepDone(guide, i) ? 'Undo' : 'Mark done'}</button>
            {/if}
          </li>
        {/each}
      </ol>
      {#if step && checks.length > 0}
        <div class="checks" role="status" aria-live="polite">
          <p class="head">{passed} of {checks.length} checks passed</p>
          <ul>
            {#each checks as c, i (i)}
              <li>
                <span class={['state', { ok: c.result?.ok, bad: c.result && !c.result.ok && guided.showFailure(current) }]} aria-hidden="true">
                  {#if c.result?.ok}
                    <svg viewBox="0 0 12 12" width="12" height="12"><path d="M2.5 6.2l2.4 2.4 4.6-5" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" /></svg>
                  {:else if c.result && guided.showFailure(current)}
                    <svg viewBox="0 0 12 12" width="12" height="12"><path d="M3 3l6 6M9 3l-6 6" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" /></svg>
                  {/if}
                </span>
                <span><span class="sr">{c.result?.ok ? 'Passed: ' : c.result && guided.showFailure(current) ? 'Failed: ' : 'Not yet: '}</span>{c.check.label}
                  {#if c.result && !c.result.ok && c.result.detail && guided.showFailure(current)}<span class="detail">{c.result.detail}</span>{/if}
                </span>
              </li>
            {/each}
          </ul>
        </div>
      {:else if current >= total}
        <p class="finished">Every step is done. Press Print lab report in the menu to keep a copy of your work.</p>
      {/if}
      {#if step && checks.length > 0 && passed < checks.length}
        <div class="help" aria-live="polite">
          {#if level >= 1}<p><strong>Hint.</strong> {firstFailing?.check.hint ?? 'Read the step again and do what it says.'}</p>{/if}
          {#if level >= 2}<p><strong>What fails.</strong> {firstFailing?.result?.detail && firstFailing.result.detail !== firstFailing.check.hint ? firstFailing.result.detail : 'Press Check my work, and the checks that fail are marked.'}</p>{/if}
          {#if level >= 3 && step.answer}<p><strong>The answer.</strong> {step.answer}</p>{/if}
        </div>
      {/if}
      <div class="actions">
        {#if step && checks.length > 0 && passed < checks.length && (level < (step.answer ? 3 : 2))}
          <button type="button" class="btn plain" onclick={() => { guided.moreHelp(guide, current); if (guided.helpLevel(current) === 2) void guided.press(ws.lab); }}>{level === 0 ? 'Give me a hint' : level === 1 ? 'More help' : 'Show the answer'}</button>
        {/if}
        <button type="button" class="btn" onclick={() => void guided.press(ws.lab)} disabled={guided.running}>{guided.running ? 'Checking' : 'Check my work'}</button>
      </div>
    {:else}
      <h2>Lab notes</h2>
      <p class="sub">{ws.lab.name}</p>
      {#if tasks.length > 0}
        <h3>Tasks</h3>
        <ol class="tasks">
          {#each tasks as t, i (i)}<li><span class="n">{String(i + 1).padStart(2, '0')}</span><span>{t}</span></li>{/each}
        </ol>
      {/if}
      <h3>Your notes</h3>
      <label class="sr" for="lab-notes">Your notes</label>
      <textarea id="lab-notes" class="field" rows="5" bind:value={notes} onchange={saveNotes} maxlength="5000" disabled={ws.lab.readOnly}></textarea>
      <p class="help">Notes are saved inside the .clc file and travel with share links.</p>
    {/if}
  </aside>
{/if}

<style>
  .strip {
    position: absolute;
    top: 72px;
    left: 16px;
    z-index: 4;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    width: 40px;
    padding: 8px 0 12px;
    max-height: calc(100% - 72px - var(--dock, 232px) - 72px);
    overflow: hidden;
  }
  .vertical {
    writing-mode: vertical-rl;
    font-size: 12.5px;
    color: var(--text-2);
    white-space: nowrap;
  }
  .lab {
    position: absolute;
    top: 72px;
    left: 16px;
    z-index: 4;
    display: flex;
    flex-direction: column;
    width: 320px;
    /* Stops above the undo and zoom bar, which is 40px high and 16px off the bottom panels. */
    max-height: calc(100% - 72px - var(--dock, 232px) - 72px);
    padding: 12px 15px 15px;
    overflow: auto;
  }
  .top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin-bottom: 8px;
  }
  .tabs button {
    padding: 0 12px;
  }
  .fold {
    margin-left: auto;
    font-size: 18px;
    line-height: 1;
  }
  .close {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--text-2);
  }
  .close + .close {
    margin-left: 0;
  }
  .close:hover {
    background: var(--surface-2);
  }
  .eyebrow {
    font-size: 12.5px;
    color: var(--text-2);
  }
  h2 {
    font-size: 18px;
    font-weight: 700;
  }
  h3 {
    margin: 14px 0 6px;
    font-size: 14px;
  }
  .sub,
  .help,
  .count {
    font-size: 12.5px;
    color: var(--text-2);
  }
  .help {
    margin-top: 8px;
  }
  .bar {
    height: 4px;
    margin: 8px 0 6px;
    border-radius: 2px;
    background: var(--surface-3);
    overflow: hidden;
  }
  .bar span {
    display: block;
    height: 100%;
    background: var(--accent);
  }
  .steps {
    margin: 12px 0 0;
    padding: 0;
    list-style: none;
  }
  .steps li {
    display: grid;
    grid-template-columns: 24px 1fr auto;
    gap: 10px;
    align-items: start;
    padding: 6px 0;
    font-size: 13.5px;
    color: var(--text-2);
  }
  .steps li.now {
    color: var(--text);
    font-weight: 600;
  }
  /* Only the step to do now is shown in full. The others take one line each. */
  .steps li:not(.now) .text {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .steps li .text {
    min-width: 0;
  }
  .steps li.done {
    color: var(--text);
  }
  .mark {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    background: var(--surface-2);
    font-size: 12px;
    color: var(--text-2);
  }
  .now .mark {
    border: 1.5px solid var(--accent);
    background: var(--surface);
    color: var(--accent);
  }
  .done .mark {
    background: var(--accent);
    color: var(--on-accent, #fff);
  }
  .tick {
    padding: 0;
    border: 0;
    background: transparent;
    font-size: 12.5px;
    color: var(--accent);
    text-decoration: underline;
  }
  .checks {
    margin-top: 10px;
    padding: 10px 12px;
    border-radius: 8px;
    background: var(--surface-2);
  }
  .head {
    font-size: 14px;
    font-weight: 600;
  }
  .checks ul {
    margin: 8px 0 0;
    padding: 0;
    list-style: none;
  }
  .checks li {
    display: grid;
    grid-template-columns: 16px 1fr;
    gap: 10px;
    padding: 3px 0;
    font-size: 13px;
  }
  /* A tick for a check that passed, a cross for one that failed, and an empty ring for one that has not run. */
  .state {
    display: grid;
    place-items: center;
    width: 16px;
    height: 16px;
    margin-top: 1px;
    border: 1.5px solid var(--border-strong, var(--border));
    border-radius: 50%;
    color: var(--text-2);
  }
  .state.ok {
    border-color: var(--good);
    color: var(--good);
  }
  .state.bad {
    border-color: var(--bad);
    color: var(--bad);
  }
  .detail {
    display: block;
    margin-top: 2px;
    font-size: 12px;
    color: var(--text-2);
  }
  .finished {
    margin-top: 12px;
    font-size: 13px;
    color: var(--text-2);
  }
  .help {
    margin-top: 10px;
    padding: 8px 12px;
    border-left: 3px solid var(--accent);
    background: var(--surface-2);
    font-size: 13px;
  }
  .help p {
    margin: 4px 0;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 12px;
  }
  .tasks {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .tasks li {
    display: grid;
    grid-template-columns: 26px 1fr;
    gap: 8px;
    padding: 4px 0;
    font-size: 13px;
  }
  .n {
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--text-2);
  }
  textarea {
    width: 100%;
    resize: vertical;
    font-family: inherit;
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
</style>
