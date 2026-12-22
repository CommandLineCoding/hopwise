import { afterDiscardCheck } from './actions';
import { ws } from './app';
import { copyText, saveFile } from './files';
import { fileNameFor } from './labfile';
import { labFileText, labFor, shareLinkFor, type LibraryLab } from './library';
import { router } from './router.svelte';
import { ui } from './ui.svelte';

/** Opens a library lab in the app, asking first if the current lab has unsaved changes. */
export function openLibraryLab(entry: LibraryLab) {
  const lab = labFor(entry);
  if (!lab) return;
  const go = async () => {
    lab.name = entry.file?.replace(/\.clc$/, '') ?? lab.name;
    await ws.open(lab, { unsaved: false });
    ui.view = 'workspace';
    router.go('/');
  };
  afterDiscardCheck(() => void go());
}

export async function copyLibraryLink(entry: LibraryLab): Promise<boolean> {
  const lab = labFor(entry);
  if (!lab) return false;
  return copyText(await shareLinkFor(lab));
}

export async function saveLibraryLab(entry: LibraryLab): Promise<void> {
  const lab = labFor(entry);
  if (!lab) return;
  await saveFile(fileNameFor(lab.name), labFileText(lab), 'application/json', 'Hopwise lab');
}
