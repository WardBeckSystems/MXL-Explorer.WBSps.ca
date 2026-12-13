/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The state of MXL DOMAIN EXPLORER in the XTM: a copy of GET /api/mxl/explorer (the domains, the open domain's
 * flows) and of GET /api/mxl/explorer/flow (the picked flow, its loudness and its history).
 *
 * Why a separate file: the face (index.ts) draws the modules, and this file talks to the Tap. The two polls run only
 * while the rack shows ("lazy off screen"). The Tap meters a flow only while this file asks for it.
 */
import { ShownTimer } from '../../src/modules/visible-loop';
import { tapBase } from '../../src/core/tap-base';

/** The Tap's address. Why: the Tap serves /api/mxl/explorer on this machine. */
const DAEMON = tapBase();

/** One flow as GET /api/mxl/explorer gives it. Why: the FLOWS module draws a row from it. */
export interface Flow {
  id: string; label: string; media_type: string; rate: number | null; channels: number; format: 'wbs' | 'mxl';
  active: boolean;
  /** ms since the last write (the latency that a reader sees); null when not known */
  age_ms: number | null;
  /** writes a second (WBS flows only) */
  write_rate_hz: number | null;
  samples_per_s: number | null;
  head: number | null;
  /** official flows: ms since a consumer last read */
  read_age_ms?: number | null;
}

/** One domain. Why: the DOMAINS module draws a row from it; `flows` is there only for the open domain. */
export interface Domain {
  id: string; label: string; description: string; path: string; format: 'wbs' | 'mxl' | 'mixed' | 'empty';
  aliases: string[]; flow_count: number; active_count: number; flows?: Flow[];
}

/** GStreamer on the Tap's machine. Why: official flows meter only through GStreamer mxlsrc. */
export interface Gst { launch: boolean; mxlsrc: boolean; path: string | null; lib_dir: string | null; checking: boolean; hint: string }

/** The reply of GET /api/mxl/explorer. */
export interface Explorer { base: string; gst: Gst; domains: Domain[] }

/** One history point: [momentary, short-term] in LUFS, null = silence or not yet full. */
export type Point = [number | null, number | null];

/** The reply of GET /api/mxl/explorer/flow. Why: the FLOW module draws its fields, bars, M, S and graph from it. */
export interface FlowDetail extends Flow {
  domain: string; description: string;
  metering: { source: 'ring' | 'gstreamer' | null; running_s?: number; frames?: number; error: string };
  peak_dbfs: (number | null)[];
  /** True peak (BS.1770-4 Annex 2, 4x oversampled) of each channel, dBTP (XTM#116); absent from an older Tap. */
  tp_dbtp?: (number | null)[];
  momentary_lufs: number | null;
  short_term_lufs: number | null;
  history: { every_ms: number; max: number; next: number; from: number; points: Point[] };
}

/** Where the Tap stands. Why: the face shows NO TAP, or an alarm when the Tap has no explorer (an older build). */
export type Online = 'yes' | 'no-tap' | 'no-explorer';

/**
 * Polls the list each 1 s and the picked flow each 250 ms, only while the rack shows.
 *
 * Why: the FLOWS lamps and ages must be current, and the FLOW meter must move. A hidden rack asks nothing, so the
 * Tap scans nothing and meters nothing (its meters stop 5 s after the last GET).
 */
class ExplorerState {
  list: Explorer | null = null;
  online: Online = 'no-tap';
  /** the open domain (its flows are listed) */
  open = '';
  /** the picked flow */
  pick: { domain: string; flow: string } | null = null;
  detail: FlowDetail | null = null;
  /** the picked flow's M / S history, 5 minutes max. */
  points: Point[] = [];
  private next: number | null = null;
  private listeners = new Set<() => void>();
  private listTimer = new ShownTimer(1000, () => void this.pollList());
  private flowTimer = new ShownTimer(250, () => void this.pollFlow());
  private busy = { list: false, flow: false };

  /** Adds a listener that runs after each reply. Why: the face updates its modules then. */
  onChange(cb: () => void): () => void { this.listeners.add(cb); return () => this.listeners.delete(cb); }
  /** Calls each listener. Why: one place tells the face to update. */
  private emit(): void { this.listeners.forEach((cb) => cb()); }

  /** Polls only while `el` shows on the screen. Why: hidden views must not load the Tap. */
  watch(el: Element): void { this.listTimer.watch(el); this.flowTimer.watch(el); }

  /**
   * Opens a domain: its flows come with the next poll. Why: the list of a 400-flow domain is large; only the open
   * domain's flows are asked for.
   */
  openDomain(id: string): void {
    if (this.open === id) return;
    this.open = id;
    void this.pollList();
  }

  /**
   * Picks a flow (null: none). The history starts again. Why: the FLOW module shows one flow; the Tap starts its
   * meter on the first GET.
   */
  pickFlow(p: { domain: string; flow: string } | null): void {
    if (p && this.pick && p.domain === this.pick.domain && p.flow === this.pick.flow) return;
    this.pick = p;
    this.detail = null;
    this.points = [];
    this.next = null;
    this.emit();
    void this.pollFlow();
  }

  /**
   * Gets GET /api/mxl/explorer once, with the open domain. Why: the timer calls this each 1 s. The first open domain
   * is the first one with flows, so the rack is never empty.
   */
  async pollList(): Promise<void> {
    if (this.busy.list) return;
    this.busy.list = true;
    let again = false;
    try {
      const q = this.open ? `?domain=${encodeURIComponent(this.open)}` : '';
      const r = await fetch(`${DAEMON}/api/mxl/explorer${q}`, { cache: 'no-store' });
      if (!r.ok) { this.online = 'no-explorer'; this.list = null; this.emit(); return; }
      this.list = await r.json();
      this.online = 'yes';
      const ds = this.list!.domains;
      if (!ds.some((d) => d.id === this.open)) {
        this.open = (ds.find((d) => d.flow_count > 0) ?? ds[0])?.id ?? '';
        again = !!this.open;
      }
    } catch {
      this.online = 'no-tap';
      this.list = null;
    } finally { this.busy.list = false; }
    if (again) return this.pollList();
    this.emit();
  }

  /**
   * Gets GET /api/mxl/explorer/flow once for the picked flow, with only the history points that are new.
   *
   * Why: the timer calls this each 250 ms; 5 minutes of history (1500 points) are sent once, then only what is new.
   */
  async pollFlow(): Promise<void> {
    const p = this.pick;
    if (!p || this.busy.flow) return;
    this.busy.flow = true;
    try {
      const since = this.next === null ? '' : `&since=${this.next}`;
      const r = await fetch(`${DAEMON}/api/mxl/explorer/flow?domain=${encodeURIComponent(p.domain)}&flow=${encodeURIComponent(p.flow)}${since}`, { cache: 'no-store' });
      if (p !== this.pick) return;
      if (!r.ok) {
        const e = await r.json().catch(() => ({ error: `HTTP ${r.status}` }));
        this.detail = null;
        this.points = [];
        this.next = null;
        this.error = String(e.error ?? e.detail ?? `HTTP ${r.status}`);
      } else {
        const d: FlowDetail = await r.json();
        const h = d.history;
        // the points continue ours when they start where ours end; else (a new meter) they replace them
        this.points = this.next !== null && h.from === this.next ? this.points.concat(h.points) : h.points.slice();
        if (this.points.length > h.max) this.points.splice(0, this.points.length - h.max);
        this.next = h.next;
        this.detail = d;
        this.error = '';
      }
    } catch {
      this.detail = null;
      this.error = '';
    } finally { this.busy.flow = false; }
    this.emit();
  }

  /** The last fault of the flow GET (no such flow …). Why: the FLOW module shows it as a dot alarm. */
  error = '';
}

/** The one state of the explorer. Why: the face and its modules share it. */
export const explorer = new ExplorerState();
