// Colours from the page's theme, and the shapes and text the canvas is drawn with.
import { Graphics, Text } from 'pixi.js';
import type { Pt } from '../geometry';

export interface Colors {
  canvas: string;
  surface: string;
  border: string;
  grid: string;
  text: string;
  text2: string;
  accent: string;
  good: string;
  bad: string;
  arp: string;
  icmp: string;
  udp: string;
  dhcp: string;
  dns: string;
  tcp: string;
  http: string;
  smtp: string;
  pop3: string;
  ospf: string;
  stp: string;
}

export function readColors(): Colors {
  const style = getComputedStyle(document.documentElement);
  const get = (name: string) => style.getPropertyValue(name).trim();
  return {
    canvas: get('--canvas'),
    surface: get('--surface'),
    border: get('--border'),
    grid: get('--grid'),
    text: get('--text'),
    text2: get('--text-2'),
    accent: get('--accent'),
    good: get('--good'),
    bad: get('--bad'),
    arp: get('--pdu-arp'),
    icmp: get('--pdu-icmp'),
    udp: get('--pdu-udp'),
    dhcp: get('--pdu-dhcp'),
    dns: get('--pdu-dns'),
    tcp: get('--pdu-tcp'),
    http: get('--pdu-http'),
    smtp: get('--pdu-smtp'),
    pop3: get('--pdu-pop3'),
    ospf: get('--pdu-ospf'),
    stp: get('--pdu-stp'),
  };
}

export const FONT = '"Inter Variable", Inter, system-ui, sans-serif';

export function makeText(text: string, size: number, weight: 400 | 600, fill: string): Text {
  return new Text({ text, style: { fontFamily: FONT, fontSize: size, fontWeight: String(weight) as '400' | '600', fill }, resolution: 2 });
}

/** A serial cable: a straight line with a zigzag in the middle of its longest run. */
export function zigzag(g: Graphics, path: Pt[]) {
  let best = 1;
  let longest = 0;
  for (let i = 1; i < path.length; i++) {
    const len = Math.hypot(path[i].x - path[i - 1].x, path[i].y - path[i - 1].y);
    if (len > longest) {
      longest = len;
      best = i;
    }
  }
  g.moveTo(path[0].x, path[0].y);
  for (let i = 1; i < path.length; i++) {
    if (i !== best || longest < 48) {
      g.lineTo(path[i].x, path[i].y);
      continue;
    }
    const a = path[i - 1];
    const b = path[i];
    const ux = (b.x - a.x) / longest;
    const uy = (b.y - a.y) / longest;
    const mid = { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
    const px = -uy * 7;
    const py = ux * 7;
    const at = (t: number, side: number) => ({ x: mid.x + ux * t + px * side, y: mid.y + uy * t + py * side });
    for (const [t, side] of [[-14, 0], [-7, 1], [0, -1], [7, 1], [14, 0]] as const) {
      const p = at(t, side);
      g.lineTo(p.x, p.y);
    }
    g.lineTo(b.x, b.y);
  }
}

/** Draws a dashed line along a path. Pixi has no dashed stroke, so the dashes are separate segments. */
export function dashed(g: Graphics, path: Pt[], dash: number, gap: number) {
  let draw = true;
  let left = dash;
  for (let i = 1; i < path.length; i++) {
    let { x, y } = path[i - 1];
    const end = path[i];
    let remaining = Math.hypot(end.x - x, end.y - y);
    if (remaining === 0) continue;
    const ux = (end.x - x) / remaining;
    const uy = (end.y - y) / remaining;
    while (remaining > 0) {
      const step = Math.min(left, remaining);
      const nx = x + ux * step;
      const ny = y + uy * step;
      if (draw) g.moveTo(x, y).lineTo(nx, ny);
      x = nx;
      y = ny;
      remaining -= step;
      left -= step;
      if (left <= 0) {
        draw = !draw;
        left = draw ? dash : gap;
      }
    }
  }
}

export function svgToCanvas(svg: string, width: number, height: number, scale: number): Promise<HTMLCanvasElement> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.onload = () => {
      const canvas = document.createElement('canvas');
      canvas.width = Math.ceil(width * scale);
      canvas.height = Math.ceil(height * scale);
      const ctx = canvas.getContext('2d');
      if (!ctx) return reject(new Error('No canvas'));
      ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
      resolve(canvas);
    };
    img.onerror = () => reject(new Error('Icon could not be drawn'));
    img.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
  });
}
