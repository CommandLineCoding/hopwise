import { afterDiscardCheck } from './actions';
import { ws } from './app';
import { copyText, saveFile } from './files';
import { fileNameFor } from './labfile';
import { findLab, labFileText, labFor, shareLinkFor, type LibraryLab } from './library';
import { settings } from './settings.svelte';
import { router } from './router.svelte';
import { ui } from './ui.svelte';

/** Opens a library lab in the app, asking first if the current lab has unsaved changes. */
export function openLibraryLab(entry: LibraryLab, before?: () => void) {
  const lab = labFor(entry);
  if (!lab) return;
  const go = async () => {
    before?.();
    lab.name = entry.file?.replace(/\.clc$/, '') ?? lab.name;
    await ws.open(lab, { unsaved: false });
    ui.view = 'workspace';
    router.go('/');
  };
  afterDiscardCheck(() => void go());
}

/** Opens the guided lab Your first ping with the tips on, after asking when there is unsaved work. */
export function openFirstPing() {
  const entry = findLab('your-first-ping');
  if (!entry) return;
  openLibraryLab(entry, () => {
    settings.tips = true;
    settings.save();
  });
}

export async function copyLibraryLink(entry: LibraryLab): Promise<boolean> {
  const lab = labFor(entry);
  if (!lab) return false;
  const url = await shareLinkFor(lab);
  if (await copyText(url)) return true;
  // The browser would not copy it. Show the link, so it can be copied by hand.
  ui.open({ kind: 'link', url });
  return false;
}

export async function saveLibraryLab(entry: LibraryLab): Promise<void> {
  const lab = labFor(entry);
  if (!lab) return;
  await saveFile(fileNameFor(lab.name), labFileText(lab), 'application/json', 'Hopwise lab');
}
