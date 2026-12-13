/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The FLOW module's 5-minute graph: momentary (M) and short-term (S) loudness on one canvas.
 *
 * - The graph is a screen in the dot-matrix material: its inks are the screens' own (green M, yellow S, red grid),
 *   the same in each theme, as every other screen of the rack.
 * - The scale is −60 … 0 LUFS, with a line each 10 LU. The −23 LUFS line (EBU R 128) is brighter.
 * - The newest point is at the right edge. Five minutes fill the width.
 *
 * Why a separate file: drawing only; index.ts gives the points.
 */
import { DM_GREEN, DM_YELLOW, DM_RED } from '../../src/views/xtm/lib/dot-name';
import type { Point } from './explorer';

/** The bottom and the top of the scale, in LUFS. Why: the speech and programme range of a broadcast flow. */
const LO = -60, HI = 0;
/** The grid and its numbers: the screen's red at 35 % and 70 %. Why: faint lines that do not hide the curves. */
// the grid in the dots' red, faint (its own: the screens' unlit dots went neutral, 2026-12-12)
const GRID = 'rgba(255, 59, 47, 0.35)', GRID_TEXT = 'rgba(255, 59, 47, 0.7)';

/**
 * Draws `points` (oldest first, `max` = 5 minutes) on `cv`, at the canvas's shown size.
 *
 * Why: the FLOW module calls it after each poll of the picked flow (each 250 ms, only while it shows).
 */
export function drawGraph(cv: HTMLCanvasElement, points: Point[], max: number): void {
  const w = cv.clientWidth || 300, h = cv.clientHeight || 100, dpr = devicePixelRatio || 1;
  if (cv.width !== Math.round(w * dpr) || cv.height !== Math.round(h * dpr)) { cv.width = Math.round(w * dpr); cv.height = Math.round(h * dpr); }
  const g = cv.getContext('2d');
  if (!g) return;
  g.setTransform(dpr, 0, 0, dpr, 0, 0);
  g.clearRect(0, 0, w, h);
  const y = (v: number) => h - ((Math.max(LO, Math.min(HI, v)) - LO) / (HI - LO)) * h;
  g.lineWidth = 1;
  g.font = '8px ui-monospace, monospace';
  g.textBaseline = 'top';
  for (let v = LO + 10; v < HI; v += 10) {
    g.strokeStyle = GRID;
    g.beginPath(); g.moveTo(0, y(v) + 0.5); g.lineTo(w, y(v) + 0.5); g.stroke();
    g.fillStyle = GRID_TEXT;
    g.fillText(String(v), 2, y(v) + 1);
  }
  g.strokeStyle = DM_RED;
  g.setLineDash([3, 3]);
  g.beginPath(); g.moveTo(0, y(-23) + 0.5); g.lineTo(w, y(-23) + 0.5); g.stroke();
  g.setLineDash([]);
  if (points.length < 2) return;
  const dx = w / Math.max(1, max - 1);
  const x = (i: number) => w - (points.length - 1 - i) * dx;
  const line = (ink: string, k: 0 | 1) => {
    g.strokeStyle = ink;
    g.lineWidth = 1.5;
    g.beginPath();
    let pen = false;
    points.forEach((p, i) => {
      const v = p[k];
      if (v === null) { pen = false; return; }
      if (pen) g.lineTo(x(i), y(v)); else g.moveTo(x(i), y(v));
      pen = true;
    });
    g.stroke();
  };
  line(DM_YELLOW, 1);
  line(DM_GREEN, 0);
}
