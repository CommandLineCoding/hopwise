import { ws } from './app';
import { chooseFile } from './files';
import { ui } from './ui.svelte';

const MAX_FILE_BYTES = 2_000_000;

/** Runs `next` straight away, or after asking when the lab in front of the person has unsaved changes. */
export function afterDiscardCheck(next: () => void) {
  if (ui.view === 'workspace' && ws.lab.unsaved && ws.lab.devices.length > 0) {
    ui.open({
      kind: 'confirm',
      title: 'Leave this lab?',
      body: `${ws.lab.name} has changes that are not saved to a file. Leaving now throws them away.`,
      confirm: 'Leave without saving',
      run: next,
    });
  } else {
    next();
  }
}

export async function startNewLab() {
  await ws.newLab();
  ui.view = 'workspace';
}

export async function openFileObject(file: File) {
  if (file.size > MAX_FILE_BYTES) {
    ui.open({ kind: 'message', title: 'This file is too large', body: 'Hopwise opens lab files up to 2 MB.' });
    return;
  }
  const failure = await ws.openText(await file.text(), file.name);
  if (failure) ui.open({ kind: 'message', title: failure.title, body: failure.detail });
  else ui.view = 'workspace';
}

export async function chooseAndOpenFile() {
  const file = await chooseFile('.clc,application/json');
  if (file) await openFileObject(file);
}

export function goToStart() {
  afterDiscardCheck(() => {
    ws.autosave();
    ui.view = 'start';
  });
}
