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
      body: `${ws.lab.name} has changes that are not saved to a file. A copy stays in Recent in this browser. Only a saved file can be opened on another computer.`,
      confirm: 'Leave',
      run: () => {
        ws.leave();
        next();
      },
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

/** A file dropped on the page. It replaces the lab in front of the person, so it asks first when that lab has unsaved changes. */
export function openDroppedFile(file: File) {
  if (!/\.clc$/i.test(file.name)) {
    ui.open({ kind: 'message', title: 'Only .clc files open here', body: `${file.name} is not a Hopwise lab file.` });
    return;
  }
  afterDiscardCheck(() => void openFileObject(file));
}

/** Starts an empty lab, after asking when the lab in front of the person has unsaved changes. */
export function startNewLabAfterCheck(before?: () => void) {
  afterDiscardCheck(() => {
    before?.();
    void startNewLab();
  });
}

export async function chooseAndOpenFile() {
  const file = await chooseFile('.clc,application/json');
  if (file) await openFileObject(file);
}

/** Goes to the start page. The lab stays in Recent, so there is nothing to confirm. */
export function goToStart() {
  ws.leave();
  ui.view = 'start';
}
