import type { Progress } from './storage';
import type { LabData } from './types';

export type View = 'start' | 'workspace' | 'unsupported' | 'notfound';

export type DialogState =
  | { kind: 'share' }
  | { kind: 'save' }
  | { kind: 'settings' }
  | { kind: 'shortcuts' }
  | { kind: 'cable'; link: number }
  | { kind: 'message'; title: string; body: string }
  | { kind: 'confirm'; title: string; body: string; confirm: string; run: () => void }
  | { kind: 'link'; url: string }
  | { kind: 'connect'; from?: number }
  | { kind: 'report' }
  | { kind: 'shared'; lab: LabData; readOnly: boolean }
  | { kind: 'restore'; id: string; lab: LabData; savedAt: number; progress?: Progress };

/** Which page is showing, and which dialog is open on it. */
class Ui {
  view = $state<View>('start');
  dialog = $state<DialogState | null>(null);
  menuOpen = $state(false);
  /** The panel on the left of the workspace: the steps of a guided lab, or the notes. */
  labPanel = $state<'guide' | 'notes' | null>(null);
  /** The left panel is folded to a thin strip. */
  labFolded = $state(false);
  /** Shown over the start page while a file is dragged onto the window. */
  dropping = $state(false);
  /** Why the page cannot run, when it cannot. */
  failure = $state('');

  open(dialog: DialogState) {
    this.menuOpen = false;
    this.dialog = dialog;
  }

  close() {
    this.dialog = null;
  }
}

export const ui = new Ui();
