/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The face of the X700 MXL DOMAIN EXPLORER (MOIP → MXL EXPLORER): each MXL domain on the Tap's machine, each flow in it, and
 * the picked flow's state and loudness.
 *
 * Why: the user asked for a domain explorer (user, 2026-12-12: "have a look at the MXL engine and be sure that there
 * is a domain explorer", "this requires the G-streamer input"). This file draws the three modules and handles the
 * clicks. explorer.ts holds the state, graph.ts draws the graph.
 *
 * - DOMAINS: one row for each domain: a lamp (green while a flow in it writes), its name (green = open), its format
 *   and its flows (active / all). Click a row to open the domain. BACK / NEXT turn the pages.
 * - FLOWS: one row for each flow of the open domain: a lamp (green while it writes), its name (its id when more flows
 *   share the name; green = picked), its rate and width, and the time since its last write. Click a row to pick the flow. BACK / NEXT turn the pages.
 * - FLOW: the picked flow: its name, its fields, a peak bar for each channel (micro POD-22, in pairs), M (momentary,
 *   400 ms) and S (short-term, 3 s) in LUFS, and a 5-minute graph of M (green) and S (yellow).
 *
 * The faults are dot alarms: NO TAP, a Tap without the explorer, no GStreamer (or no mxlsrc) while official MXL
 * domains exist, and a meter's fault.
 */
import { registerApiHover, type ApiTarget } from '../../src/app/api-hover';
import { dotName, setDotName, setDotAlarm, clearDotAlarm } from '../../src/views/xtm/lib/dot-name';
import { esc } from '../../src/modules/wbs-module';
import { putText } from '../../src/modules/visible-loop';
import { Pod22Rack8 } from '../../src/meters/pod22';
import { explorer, type Domain, type Flow, type FlowDetail } from './explorer';
import { drawGraph } from './graph';

/** Characters of a domain's name. Why: the DOMAINS module is two widths; its rows keep room for the counts. */
const DOM_COLS = 22;
/** Characters of a flow's name. Why: the FLOWS module is three widths; its rows keep room for rate and age. */
const FLOW_COLS = 34;
/** Characters of each FLOW screen. Why: the FLOW module is two widths. */
const SCREEN_COLS = 16;
/** Characters of an alarm. Why: two lines of big yellow letters fit the module's width. */
const ALARM_COLS = 14;

/** A time in ms as a short age: 12 MS, 5 S, 12 MIN, 3 H, 2 D. Why: the rows show the time since the last write. */
export function age(ms: number | null | undefined): string {
  if (ms === null || ms === undefined) return '--';
  if (ms < 1000) return `${Math.round(ms)} MS`;
  const s = ms / 1000;
  if (s < 90) return `${Math.round(s)} S`;
  if (s < 5400) return `${Math.round(s / 60)} MIN`;
  if (s < 172800) return `${Math.round(s / 3600)} H`;
  return `${Math.round(s / 86400)} D`;
}

/** A flow's rate and width: "48K 2CH", "44.1K 1CH", "VIDEO 30FPS". Why: the FLOWS rows and the FLOW fields. */
export function shape(f: Pick<Flow, 'media_type' | 'rate' | 'channels'>): string {
  if (!f.media_type.startsWith('audio')) return `${(f.media_type.split('/')[0] || 'DATA').toUpperCase()}${f.rate ? ` ${+f.rate.toFixed(2)}FPS` : ''}`;
  const r = f.rate ? `${+(f.rate / 1000).toFixed(1)}K` : '--';
  return `${r} ${f.channels}CH`;
}

/** A LUFS value for a dot screen: "-23.0", or "--" (silence or a window not yet full). */
const lu = (v: number | null): string => (v === null ? '--' : v.toFixed(1));

/**
 * Gives the HTML of the three modules (empty lists; the polls fill them).
 *
 * Why: the view draws the bay once. The lists are drawn again only when their rows change.
 */
function bayHtml(): string {
  const top = '<div class="wbs-mod-top"><span>WBS</span><i class="wbs-screw"></i><span>X700</span></div>';
  const pager = (k: string) => `<div class="mxe-pager">
      <button type="button" class="wbs-key" data-mxe-back="${k}" title="The page before">BACK</button>
      <span class="mxe-page" data-mxe-page="${k}"></span>
      <button type="button" class="wbs-key" data-mxe-next="${k}" title="The next page">NEXT</button></div>`;
  return `<div class="wbs-bay ir-bay mxe-bay">
    <section class="wbs-mod ir-mod mxe-mod mxe-domains" data-rack-units="2" style="--rack-units:2" aria-label="MXL domains">${top}
      <div class="mxe-alarm" data-mxe-alarm="domains"></div>
      <div class="wbs-mod-grp mxe-listgrp" data-title="DOMAINS"><div class="mxe-list" data-mxe-list="domains"></div></div>
      ${pager('domains')}
      <div class="wbs-mod-grp" data-title="GSTREAMER"><div class="mxe-line" data-mxe-gst title="GStreamer reads the official MXL flows (mxlsrc)">--</div></div>
      <div class="wbs-mod-does">DOMAINS</div>
    </section>
    <section class="wbs-mod ir-mod mxe-mod mxe-flows" data-rack-units="3" style="--rack-units:3" aria-label="MXL flows">${top}
      <div class="mxe-alarm" data-mxe-alarm="flows"></div>
      <div class="wbs-mod-grp mxe-listgrp" data-title="FLOWS" data-mxe-flows-title><div class="mxe-list" data-mxe-list="flows"></div></div>
      ${pager('flows')}
      <div class="wbs-mod-does">FLOWS</div>
    </section>
    <section class="wbs-mod ir-mod mxe-mod mxe-flow" data-rack-units="2" style="--rack-units:2" aria-label="MXL flow">${top}
      <div class="wbs-mod-grp" data-title="FLOW"><span class="mxe-name" data-mxe-name></span></div>
      <div class="mxe-alarm" data-mxe-alarm="flow"></div>
      <div class="mxe-fields" data-mxe-fields></div>
      <div class="wbs-mod-grp mxe-meter" data-title="PEAK"><div class="rc-tx-bars mxe-bars" data-mxe-bars></div></div>
      <div class="wbs-mod-grp" data-title="LOUDNESS LUFS"><div class="mxe-ms">
        <span data-mxe-m title="Momentary loudness (400 ms), LUFS"></span>
        <span data-mxe-s title="Short-term loudness (3 s), LUFS"></span>
      </div></div>
      <div class="wbs-mod-grp mxe-graphgrp" data-title="5 MIN · M GREEN · S YELLOW"><canvas class="mxe-graph" data-mxe-graph title="Five minutes: momentary (green) and short-term (yellow) loudness, −60 … 0 LUFS; dashed: −23 LUFS"></canvas></div>
      <div class="wbs-mod-does">FLOW</div>
    </section>
  </div>`;
}

/** The fields of the FLOW module, in order: [key, legend, title]. Why: one list draws the lines and their tooltips. */
const FIELDS: [string, string, string][] = [
  ['format', 'FORMAT', 'WBS: a Ward-Beck ring (read directly). MXL: an official MXL SDK flow (read through GStreamer mxlsrc)'],
  ['shape', 'RATE', 'The sample rate and the channels (video: the grain rate)'],
  ['age', 'LAST WRITE', 'The time since the writer last wrote: the latency that a reader sees'],
  ['writes', 'WRITES/S', 'Writes a second, measured between two scans (WBS flows)'],
  ['samples', 'SAMPLES/S', 'Samples a second, measured from the write head between two scans'],
  ['read', 'LAST READ', 'The time since a consumer last read (official flows)'],
  ['meter', 'METER', 'How the Tap reads this flow for the meter: ring or GStreamer'],
];

/**
 * The view of MXL DOMAIN EXPLORER: it draws the bay, fills the lists, moves the meter and handles the clicks.
 *
 * Why: the XTM shows this view under MOIP → MXL EXPLORER.
 */
export class MxlExplorerView {
  private page = { domains: 0, flows: 0 };
  private rows = { domains: 8, flows: 12 };
  private sig = { domains: '', flows: '' };
  private bars: Pod22Rack8 | null = null;
  private barsCh = -1;
  private flowKey = '';
  private fitted = false;

  constructor(private el: HTMLElement) {}

  /**
   * Draws the bay, connects it to the state and starts the polls while the view shows.
   *
   * Why: the XTM calls this once when it makes the view.
   */
  build(): this {
    this.el.innerHTML = bayHtml();
    this.el.querySelector('[data-mxe-fields]')!.innerHTML = FIELDS.map(([k, l, t]) => `<div title="${esc(t)}"><b>${l}</b><span data-mxe-f="${k}">--</span></div>`).join('');
    explorer.onChange(() => this.paint());
    explorer.watch(this.el);
    this.el.addEventListener('click', (e) => this.click(e));
    // the rows a page holds follow the module's height (the bay fits the tab, never a scroll bar)
    new ResizeObserver(() => this.fit()).observe(this.el);
    registerApiHover((el) => this.apiOf(el));
    this.paint();
    return this;
  }

  /**
   * Counts the rows that each list can hold and draws the lists again when the count changes.
   *
   * Why: the modules shrink with the tab; a page holds what fits, BACK / NEXT show the rest.
   */
  private fit(): void {
    let changed = false;
    for (const k of ['domains', 'flows'] as const) {
      const list = this.el.querySelector<HTMLElement>(`[data-mxe-list="${k}"]`);
      const row = list?.querySelector<HTMLElement>('.mxe-row');
      if (!list || !row || !list.clientHeight) continue;
      const pitch = row.offsetHeight + 2;
      const n = Math.max(3, Math.floor((list.clientHeight + 2) / pitch));
      if (n !== this.rows[k]) { this.rows[k] = n; this.sig[k] = ''; changed = true; }
    }
    if (changed) this.paint();
  }

  /** Draws all three modules from the state. Why: the state calls this after each reply. */
  private paint(): void {
    const on = explorer.online, list = explorer.list;
    const off = on === 'no-tap' ? 'NO TAP' : on === 'no-explorer' ? 'NO EXPLORER: the Tap has no /api/mxl/explorer; restart the Tap with this build' : '';
    this.el.querySelectorAll('.mxe-mod').forEach((m) => m.classList.toggle('ir-idle', !!off));
    const domAlarm = this.el.querySelector('[data-mxe-alarm="domains"]');
    const gst = list?.gst;
    const official = (list?.domains ?? []).some((d) => d.format === 'mxl' || d.format === 'mixed');
    if (off) setDotAlarm(domAlarm, off, ALARM_COLS);
    else if (gst && official && !gst.checking && !gst.mxlsrc) setDotAlarm(domAlarm, `${gst.launch ? 'NO MXLSRC' : 'NO GSTREAMER'}: ${gst.hint}`, ALARM_COLS);
    else clearDotAlarm(domAlarm);
    putText(this.el.querySelector('[data-mxe-gst]')!, !gst ? '--' : gst.checking ? 'LOOKING …' : gst.mxlsrc ? 'MXLSRC READY' : gst.launch ? 'NO MXLSRC' : 'NOT FOUND');
    this.el.querySelector('[data-mxe-gst]')!.setAttribute('title', gst ? `gst-launch-1.0: ${gst.path ?? 'not found'}\nlibmxl: ${gst.lib_dir ?? 'not found'}${gst.hint ? `\n${gst.hint}` : ''}` : '');
    this.paintDomains(list?.domains ?? []);
    const open = list?.domains.find((d) => d.id === explorer.open);
    this.paintFlows(open);
    this.paintFlow(explorer.detail);
    // the first rows drawn give the row pitch: count again once they are there
    if (!this.fitted && this.el.querySelector('[data-mxe-list="flows"] .mxe-row')) { this.fitted = true; requestAnimationFrame(() => this.fit()); }
  }

  /**
   * Gives the rows of page `k` of `items`, and writes the page screen ("2/5").
   *
   * Why: both lists turn pages the same way.
   */
  private pageOf<T>(k: 'domains' | 'flows', items: T[]): T[] {
    const n = this.rows[k], pages = Math.max(1, Math.ceil(items.length / n));
    this.page[k] = Math.min(this.page[k], pages - 1);
    setDotName(this.el.querySelector(`[data-mxe-page="${k}"]`), `${this.page[k] + 1}/${pages}`, 6, 'red');
    this.el.querySelector<HTMLButtonElement>(`[data-mxe-back="${k}"]`)!.disabled = this.page[k] === 0;
    this.el.querySelector<HTMLButtonElement>(`[data-mxe-next="${k}"]`)!.disabled = this.page[k] >= pages - 1;
    return items.slice(this.page[k] * n, this.page[k] * n + n);
  }

  /**
   * Fills the DOMAINS list: a row for each domain of the page.
   *
   * Why: the user opens a domain here. The rows are drawn again only when a name, a lamp or the open domain changes.
   */
  private paintDomains(ds: Domain[]): void {
    const rows = this.pageOf('domains', ds);
    const sig = rows.map((d) => `${d.id}|${d.label}|${d.active_count > 0}|${d.id === explorer.open}|${d.format}|${d.active_count}/${d.flow_count}`).join('\n') + `#${this.rows.domains}`;
    if (sig === this.sig.domains) return;
    this.sig.domains = sig;
    this.el.querySelector('[data-mxe-list="domains"]')!.innerHTML = rows.map((d) => {
      const openNow = d.id === explorer.open, live = d.active_count > 0;
      const title = `${d.label} (${d.id})${d.aliases.length ? `, also ${d.aliases.join(', ')}` : ''}\n${d.path}\n${d.format.toUpperCase()}: ${d.active_count} of ${d.flow_count} flows write${d.description ? `\n${d.description}` : ''}`;
      return `<button type="button" class="mxe-row${openNow ? ' active' : ''}" data-mxe-domain="${esc(d.id)}" aria-pressed="${openNow}" title="${esc(title)}">
        <i class="mxe-lamp${live ? ' lit' : ''}"></i>${dotName(d.label, DOM_COLS, '', openNow ? 'green' : 'red')}
        <span class="mxe-meta">${d.format.toUpperCase()} ${d.active_count}/${d.flow_count}</span></button>`;
    }).join('');
  }

  /**
   * Fills the FLOWS list: a row for each flow of the open domain's page; between redraws only the ages change.
   *
   * Why: the user picks a flow here; the lamps and ages must follow the writers each second.
   */
  private paintFlows(d: Domain | undefined): void {
    const grp = this.el.querySelector<HTMLElement>('[data-mxe-flows-title]')!;
    const t = d ? `FLOWS · ${d.label.toUpperCase()}` : 'FLOWS';
    if (grp.dataset.title !== t) grp.dataset.title = t;
    const fl = d?.flows ?? [];
    const rows = this.pageOf('flows', fl);
    const pick = explorer.pick;
    // a label that more flows share (the racks' outputs) shows the flow's id instead, so each row is its own
    const seen = new Map<string, number>();
    fl.forEach((f) => seen.set(f.label, (seen.get(f.label) ?? 0) + 1));
    const nameOf = (f: Flow) => ((seen.get(f.label) ?? 0) > 1 ? f.id : f.label);
    const isPick = (f: Flow) => !!pick && pick.domain === d?.id && pick.flow === f.id;
    const sig = (d?.id ?? '') + rows.map((f) => `${f.id}|${nameOf(f)}|${f.active}|${isPick(f)}`).join('\n') + `#${this.rows.flows}`;
    const list = this.el.querySelector('[data-mxe-list="flows"]')!;
    if (sig !== this.sig.flows) {
      this.sig.flows = sig;
      list.innerHTML = rows.map((f) => {
        const title = `${f.label} (${f.id})\n${f.media_type}, ${f.format.toUpperCase()}${f.active ? '' : '\nnot writing'}`;
        return `<button type="button" class="mxe-row${isPick(f) ? ' active' : ''}" data-mxe-flow="${esc(f.id)}" aria-pressed="${isPick(f)}" title="${esc(title)}">
          <i class="mxe-lamp${f.active ? ' lit' : ''}"></i>${dotName(nameOf(f), FLOW_COLS, '', isPick(f) ? 'green' : 'red')}
          <span class="mxe-meta">${esc(shape(f))}</span><span class="mxe-age" data-mxe-age></span></button>`;
      }).join('');
    }
    const ages = list.querySelectorAll('[data-mxe-age]');
    rows.forEach((f, i) => { if (ages[i]) putText(ages[i]!, age(f.age_ms)); });
  }

  /**
   * Fills the FLOW module from the picked flow's reply: name, fields, peak bars, M, S, graph, and its alarm.
   *
   * Why: the user sees the picked flow's state and loudness here.
   */
  private paintFlow(f: FlowDetail | null): void {
    const pick = explorer.pick;
    const name = this.el.querySelector('[data-mxe-name]');
    const alarm = this.el.querySelector('[data-mxe-alarm="flow"]');
    const audio = !!f && f.media_type.startsWith('audio');
    setDotName(name, f ? f.label : pick ? 'WAIT' : 'PICK A FLOW', SCREEN_COLS, f?.active ? 'green' : 'red', 2);
    const err = explorer.error || (audio ? f!.metering.error : '');
    if (err) setDotAlarm(alarm, err, ALARM_COLS); else clearDotAlarm(alarm);
    const set = (k: string, v: string) => { const e = this.el.querySelector(`[data-mxe-f="${k}"]`); if (e) putText(e, v); };
    set('format', f ? `${f.format.toUpperCase()} ${f.media_type}` : '--');
    set('shape', f ? shape(f) : '--');
    set('age', f ? age(f.age_ms) : '--');
    set('writes', f?.write_rate_hz != null ? f.write_rate_hz.toFixed(1) : '--');
    set('samples', f?.samples_per_s != null ? Math.round(f.samples_per_s).toString() : '--');
    set('read', f && f.format === 'mxl' ? age(f.read_age_ms) : '--');
    set('meter', !f ? '--' : !audio ? 'NOT AUDIO' : f.metering.source === 'gstreamer' ? 'GSTREAMER' : f.metering.source === 'ring' ? 'RING' : '--');
    // the bars: one for each channel, in pairs (max. 8); made again when the width changes
    const ch = audio ? Math.max(1, Math.min(8, f!.channels)) : 0;
    const key = pick ? `${pick.domain}/${pick.flow}` : '';
    if (ch !== this.barsCh || key !== this.flowKey) {
      this.barsCh = ch;
      this.flowKey = key;
      const host = this.el.querySelector<HTMLElement>('[data-mxe-bars]')!;
      host.className = 'rc-tx-bars mxe-bars';
      host.innerHTML = Array.from({ length: Math.ceil(Math.max(ch, 2) / 2) }, (_, p) =>
        `<span class="rc-tx-pair">${[2 * p, 2 * p + 1].filter((c) => c < Math.max(ch, 2)).map((c) => `<div class="rc-tx-bar" data-meter-ch="${c}"></div>`).join('')}</span>`).join('');
      this.bars = new Pod22Rack8(host, 8, true);
    }
    const peaks = audio ? f!.peak_dbfs.map((p) => (p === null ? -120 : p)) : [];
    // the bar is the sample peak, its peak mark the true peak (dBTP, XTM#116) when the Tap gives it
    const tps = audio && f!.tp_dbtp ? f!.tp_dbtp.map((p, i) => (p === null ? peaks[i] ?? -120 : p)) : peaks;
    this.bars?.render(peaks.length ? { peak: tps, rms: peaks } : null);
    const ms = audio && f!.metering.source;
    setDotName(this.el.querySelector('[data-mxe-m]'), `M ${ms ? lu(f!.momentary_lufs) : '--'}`, 8, ms && f!.momentary_lufs !== null ? 'green' : 'red');
    setDotName(this.el.querySelector('[data-mxe-s]'), `S ${ms ? lu(f!.short_term_lufs) : '--'}`, 8, ms && f!.short_term_lufs !== null ? 'yellow' : 'red');
    const cv = this.el.querySelector<HTMLCanvasElement>('[data-mxe-graph]');
    if (cv) drawGraph(cv, explorer.points, f?.history.max ?? 1500);
  }

  /**
   * Handles a click: a domain row opens it, a flow row picks it, BACK / NEXT turn a page.
   *
   * Why: one listener on the bay serves every row, also after each new drawing.
   */
  private click(e: Event): void {
    const t = e.target as HTMLElement;
    if (explorer.online !== 'yes') return;
    const back = t.closest<HTMLElement>('[data-mxe-back]'), next = t.closest<HTMLElement>('[data-mxe-next]');
    if (back || next) {
      const k = (back ?? next)!.dataset[back ? 'mxeBack' : 'mxeNext'] as 'domains' | 'flows';
      this.page[k] = Math.max(0, this.page[k] + (back ? -1 : 1));
      this.sig[k] = '';
      this.paint();
      return;
    }
    const dom = t.closest<HTMLElement>('[data-mxe-domain]');
    if (dom) {
      this.page.flows = 0;
      this.sig.domains = '';
      explorer.openDomain(dom.dataset.mxeDomain!);
      this.paint();
      return;
    }
    const fl = t.closest<HTMLElement>('[data-mxe-flow]');
    if (fl && explorer.open) explorer.pickFlow({ domain: explorer.open, flow: fl.dataset.mxeFlow! });
  }

  /**
   * Gives the API call of the row or screen under the pointer (null: not part of this rack).
   *
   * Why: the API hover shows the user the GET behind each row; the explorer only reads.
   */
  private apiOf(el: Element): ApiTarget | null {
    if (!this.el.contains(el)) return null;
    const h = el as HTMLElement;
    const dom = h.closest<HTMLElement>('[data-mxe-domain]');
    if (dom) {
      const d = explorer.list?.domains.find((x) => x.id === dom.dataset.mxeDomain);
      return { module: 'MXL EXPLORER DOMAINS', does: 'Each MXL domain on the Tap\'s machine', control: dom.dataset.mxeDomain!, value: d ? `${d.format} · ${d.active_count}/${d.flow_count} flows` : '--', method: 'GET', path: `/api/mxl/explorer?domain=${dom.dataset.mxeDomain}`, read: '/api/mxl/explorer → .domains[]' };
    }
    const fl = h.closest<HTMLElement>('[data-mxe-flow]');
    if (fl) {
      const f = explorer.list?.domains.find((x) => x.id === explorer.open)?.flows?.find((x) => x.id === fl.dataset.mxeFlow);
      return { module: 'MXL EXPLORER FLOWS', does: 'Each flow of the open domain', control: f?.label ?? fl.dataset.mxeFlow!, value: f ? `${f.active ? 'writing' : 'not writing'} · ${age(f.age_ms)}` : '--', method: 'GET', path: `/api/mxl/explorer/flow?domain=${explorer.open}&flow=${fl.dataset.mxeFlow}`, read: `/api/mxl/explorer?domain=${explorer.open} → .domains[].flows[]` };
    }
    if (h.closest('.mxe-flow') && explorer.pick) {
      const p = explorer.pick, d = explorer.detail;
      return { module: 'MXL EXPLORER FLOW', does: 'The picked flow: state, peaks, M and S loudness, 5 minutes of history', control: d?.label ?? p.flow, value: d ? `M ${lu(d.momentary_lufs)} · S ${lu(d.short_term_lufs)} LUFS` : '--', method: 'GET', path: `/api/mxl/explorer/flow?domain=${p.domain}&flow=${p.flow}`, read: '/api/mxl/explorer/flow → .momentary_lufs, .short_term_lufs, .history' };
    }
    return null;
  }
}
