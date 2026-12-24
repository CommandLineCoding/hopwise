export type Theme = 'system' | 'light' | 'dark';
export type Grid = 'dots' | 'lines' | 'off';
export type Speed = 'slow' | 'normal' | 'fast';

/** Real milliseconds that one simulated millisecond takes to play while frames are on cables. */
export const SPEED_FACTOR: Record<Speed, number> = { slow: 1000, normal: 500, fast: 125 };

const KEY = 'hopwise:settings';

interface Stored {
  theme: Theme;
  grid: Grid;
  snap: boolean;
  termSize: number;
  portNames: boolean;
  speed: Speed;
  tips: boolean;
  /** The device picker and the packet list at the bottom can be folded to a thin bar. */
  pickerFolded: boolean;
  pduFolded: boolean;
  /** Names beside the icons of the tools. */
  toolLabels: boolean;
}

const defaults: Stored = { theme: 'system', grid: 'dots', snap: true, termSize: 12, portNames: true, speed: 'normal', tips: true, pickerFolded: false, pduFolded: false, toolLabels: false };

function read(): Stored {
  try {
    const raw = localStorage.getItem(KEY);
    if (raw) return { ...defaults, ...(JSON.parse(raw) as Partial<Stored>) };
  } catch {
    // Storage can be blocked. The defaults are fine.
  }
  return { ...defaults };
}

class Settings {
  theme = $state<Theme>('system');
  grid = $state<Grid>('dots');
  snap = $state(true);
  termSize = $state(12);
  portNames = $state(true);
  speed = $state<Speed>('normal');
  tips = $state(true);
  pickerFolded = $state(false);
  pduFolded = $state(false);
  toolLabels = $state(false);

  constructor() {
    Object.assign(this, read());
  }

  save() {
    const value: Stored = {
      theme: this.theme,
      grid: this.grid,
      snap: this.snap,
      termSize: this.termSize,
      portNames: this.portNames,
      speed: this.speed,
      tips: this.tips,
      pickerFolded: this.pickerFolded,
      pduFolded: this.pduFolded,
      toolLabels: this.toolLabels,
    };
    try {
      localStorage.setItem(KEY, JSON.stringify(value));
    } catch {
      // Not saved. The settings still apply until the page closes.
    }
  }

  applyTheme() {
    const root = document.documentElement;
    if (this.theme === 'system') root.removeAttribute('data-theme');
    else root.setAttribute('data-theme', this.theme);
  }
}

export const settings = new Settings();
