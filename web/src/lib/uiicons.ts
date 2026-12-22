import menu from '../assets/icons/menu.svg?raw';
import select from '../assets/icons/select.svg?raw';
import inspect from '../assets/icons/inspect.svg?raw';
import del from '../assets/icons/delete.svg?raw';
import note from '../assets/icons/note.svg?raw';
import draw from '../assets/icons/draw.svg?raw';
import simplePdu from '../assets/icons/simple-pdu.svg?raw';
import complexPdu from '../assets/icons/complex-pdu.svg?raw';
import close from '../assets/icons/close.svg?raw';
import undo from '../assets/icons/undo.svg?raw';
import redo from '../assets/icons/redo.svg?raw';
import search from '../assets/icons/search.svg?raw';
import statusSuccess from '../assets/icons/status-success.svg?raw';
import statusFailed from '../assets/icons/status-failed.svg?raw';
import statusProgress from '../assets/icons/status-progress.svg?raw';
import { inlineIcon } from './kinds';

export const uiIcons = {
  menu,
  select,
  inspect,
  delete: del,
  note,
  draw,
  'simple-pdu': simplePdu,
  'complex-pdu': complexPdu,
  close,
  undo,
  redo,
  search,
} as const;

export type UiIconName = keyof typeof uiIcons;

export const iconHtml = (name: UiIconName): string => inlineIcon(uiIcons[name]);

/** Status dots take their colour from the theme tokens, so they are drawn here instead of using the files. */
export const statusSvg = { successful: statusSuccess, failed: statusFailed, in_progress: statusProgress };
