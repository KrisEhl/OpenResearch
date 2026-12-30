import { useId, useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent, type MouseEvent, type ReactNode } from "react";
import { useHotkey } from "@tanstack/react-hotkeys";
import { m } from "@/paraglide/messages.js";
import { ltr } from "@/utils/i18n";
import { fmtNumber, type Run } from "@/api/api";
import type { LocalExperiment, MainMetric } from "@/api/api.gen";
import { fmtSignal } from "@/utils/runs/monitor/format";
import type { SignalSpec } from "@/api/runMonitorTypes";
import { runActive, runDisplay } from "@/utils/runs/runDisplay";
import { getLocale } from "@/paraglide/runtime.js";
import { tabOpenGestureHandlers, type TabOpenIntent } from "@/utils/tabPreview";
import { StatusBadge } from "./StatusBadge";
import { RunTiming } from "./RunTiming";
import { useBoxSize } from "@/hooks/useBoxSize";
import { ticks } from "@/components/runs/blocks/Chart";
import { Button, DataTable, SEGMENTED_CLASS_NAME, type DataColumn } from "@/components/ui";
import { useStored } from "@/utils/stored";
import { ResizeHandle } from "@/components/ui/ResizeHandle";
import { MainMetricMenu } from "./MainMetricMenu";

type Better = "lower" | "higher";
type Axis = "experiment" | "time";

interface Reading {
  ordinal: number;
  experiment: LocalExperiment;
  run: Run;
  value: number;
  live: boolean;
  rerun: boolean;
  tentative: boolean;
  at: number;
  ownGain: number | null;
}

interface Measured extends Reading {
  kept: boolean;
  bestBefore: number | null;
  won: boolean;
  delta: number | null;
}

interface Missing {
  ordinal: number;
  experiment: LocalExperiment;
  run: Run | undefined;
  unavailable: boolean;
}

const MARGIN = { top: 16, end: 20, bottom: 56, start: 20 };
const LINE = 20;
const LABEL_MAX = 260;
const LABEL_GAP = 8;
const LABEL_COUNT = 4;
const CHAR_WIDTH = 6.5;
const HOVER_RADIUS = 18;
const TICK = 4;
const LIST_HEIGHT_KEY = "orx:experiments-climb-list-height";
const LIST_MIN_HEIGHT = 96;
const RANGE_KEY = "orx:experiments-climb-range:";
const VALUE_RANGE_KEY = "orx:experiments-climb-value-range:";
const AXIS_KEY = "orx:experiments-climb-axis";
const Y_TICK_SPACING = 56;
const X_TICK_SPACING = 80;
const TIME_TICK_SPACING = 120;
const SEGMENTED = `${SEGMENTED_CLASS_NAME} flex-none [&_button]:px-2 [&_button]:text-xs`;
const HEAD_ROW = "[&_th]:h-8 [&_th]:px-2 [&_th]:font-normal [&_th:first-child]:ps-5 [&_th:last-child]:pe-5";
const BODY_ROW = "cursor-pointer border-t border-divider-subtle [&_td]:h-8 [&_td]:px-2 [&_td:first-child]:ps-5 [&_td:last-child]:pe-5 hover:bg-surface";

interface ShownRange {
  from: number | null;
  to: number | null;
  since: number | null;
  until: number | null;
}

const ALL_SHOWN: ShownRange = { from: null, to: null, since: null, until: null };
const showsAll = (range: ShownRange) => range.from === null && range.to === null && range.since === null;

interface ValueRange {
  lo: number;
  hi: number;
}

const isRecord = (saved: unknown): saved is Record<string, unknown> => typeof saved === "object" && saved !== null;

function savedRange(saved: unknown): ShownRange | null {
  if (!isRecord(saved)) return null;
  const end = (value: unknown) => (typeof value === "number" && Number.isInteger(value) && value >= 1 ? value : null);
  const { since, until } = saved;
  const timed = typeof since === "number" && typeof until === "number" && Number.isFinite(since) && until > since;
  const range = { from: end(saved.from), to: end(saved.to), since: timed ? since : null, until: timed ? until : null };
  return showsAll(range) ? null : range;
}

function savedValueRange(saved: unknown): ValueRange | null {
  if (!isRecord(saved)) return null;
  const { lo, hi } = saved;
  return typeof lo === "number" && typeof hi === "number" && Number.isFinite(lo) && Number.isFinite(hi) && hi > lo ? { lo, hi } : null;
}

const savedAxis = (saved: unknown): Axis | null => (saved === "experiment" || saved === "time" ? saved : null);

const savedHeight = (saved: unknown) => (typeof saved === "number" && saved > 0 ? saved : null);

const titleOf = (experiment: LocalExperiment) => experiment.title || experiment.slug;

const headlineOf = (run: Run) => {
  const headline = run.monitor?.headline;
  const value = headline?.value;
  return headline && typeof value === "number" && Number.isFinite(value) ? { name: headline.name, label: headline.label, value } : null;
};

export function measureClimb(experiments: LocalExperiment[], runs: Run[], metric?: MainMetric | null) {
  const runsByExperiment = new Map<string, Run[]>();
  for (const run of runs) {
    const list = runsByExperiment.get(run.experimentId);
    if (list) list.push(run);
    else runsByExperiment.set(run.experimentId, [run]);
  }
  const ordered = [...experiments]
    .sort((a, b) => a.createdAt - b.createdAt)
    .map((experiment) => ({ experiment, runs: [...(runsByExperiment.get(experiment.id) ?? [])].sort((a, b) => b.createdAt - a.createdAt) }));
  const candidates = ordered.map(({ experiment, runs: own }) => {
    const settled = own.find((run) => !runActive(run.status) && headlineOf(run));
    const newest = own.at(0);
    const reading = [settled, newest].find((run) => run && headlineOf(run));
    return { experiment, own, newest, reading };
  });
  const counts = new Map<string, number>();
  for (const { reading } of candidates) {
    const headline = reading && headlineOf(reading);
    if (headline) counts.set(headline.name, (counts.get(headline.name) ?? 0) + 1);
  }
  const signalOf = (signal: string) => {
    const specs = ordered.flatMap(({ runs: own }) => own).flatMap((run) => run.monitor?.signals[signal] ?? []);
    return specs.find((found) => found.better) ?? specs.at(0);
  };
  const options = [...counts].sort((a, b) => b[1] - a[1]).flatMap(([signal]): MainMetric[] => {
    const found = signalOf(signal);
    return found?.better && !found.labels ? [{ name: signal, label: found.label || signal, better: found.better }] : [];
  });
  const chosen = metric && counts.has(metric.name) ? metric : null;
  const name = chosen?.name ?? [...counts].sort((a, b) => b[1] - a[1])[0]?.[0];
  if (!name) return null;
  const found = signalOf(name);
  const better = chosen?.better ?? found?.better;
  if (!found || !better || found.labels) return null;
  const spec = { ...found, better };

  const gainSignal = ordered.flatMap(({ runs: own }) => own).flatMap((run) => Object.entries(run.monitor?.signals ?? {})).find(([, signal]) => signal["gain-of"] === name)?.[0];
  const ownGainOf = (own: Run[]) => {
    const gains = own.flatMap((run) => {
      const gain = gainSignal === undefined ? null : run.monitor?.bindings[gainSignal];
      return typeof gain === "number" && Number.isFinite(gain) ? [gain] : [];
    });
    return gains.length === 0 ? null : gains.reduce((sum, gain) => sum + gain, 0);
  };

  let label = name;
  const readings: Reading[] = [];
  const missing: Missing[] = [];
  candidates.forEach(({ experiment, own, newest }, index) => {
    const run = own.find((candidate) => !runActive(candidate.status) && headlineOf(candidate)?.name === name) ?? (newest && headlineOf(newest)?.name === name ? newest : undefined);
    const headline = run && headlineOf(run);
    if (!run || !headline) {
      const monitor = newest?.monitor;
      const unavailable = !!newest && !runActive(newest.status) && (!monitor || !!monitor.unavailable);
      missing.push({ ordinal: index + 1, experiment, run: newest, unavailable });
      return;
    }
    label = headline.label || label;
    const live = runActive(run.status);
    readings.push({
      ordinal: index + 1,
      experiment,
      run,
      value: headline.value,
      live,
      rerun: !live && !!newest && runActive(newest.status),
      tentative: !live && run.monitor?.availability?.state === "rebuilding",
      at: run.endedAt ?? run.updatedAt,
      ownGain: ownGainOf(own),
    });
  });
  if (readings.length === 0) return null;
  return { label: chosen?.label ?? label, spec, better, readings, missing, total: ordered.length, options, metric: metric ?? null };
}

type Climb = NonNullable<ReturnType<typeof measureClimb>>;

function plain(spec: SignalSpec, value: number) {
  const scaled = value * (spec.scale ?? 1);
  const size = Math.abs(scaled);
  if (spec.as || (size !== 0 && size < 1e-6)) return fmtSignal({ ...spec, digits: undefined }, value);
  const whole = size === 0 ? 0 : Math.floor(Math.log10(size)) + 1;
  const options: Intl.NumberFormatOptions = {
    maximumSignificantDigits: Math.min(21, Math.max(3, whole)),
    ...(spec.sign ? { signDisplay: "exceptZero" } : {}),
    ...(spec.unit === "%" ? { style: "unit", unit: "percent" } : {}),
  };
  return new Intl.NumberFormat(getLocale(), options).format(scaled);
}

function climb(readings: Reading[], better: Better): Measured[] {
  let best: number | null = null;
  return [...readings].sort((a, b) => a.ordinal - b.ordinal).map((point) => {
    const kept = point.run.status === "done" && (best === null || (better === "lower" ? point.value < best : point.value > best));
    const own = point.ownGain;
    const delta = own !== null ? (better === "lower" ? -own : own) : best === null ? null : point.value - best;
    const measured = { ...point, kept, bestBefore: best, won: own === null ? kept : own > 0 && !point.live, delta };
    if (kept) best = point.value;
    return measured;
  });
}

function Choices<T extends string>({ label, value, choices, onChange }: { label: string; value: T; choices: { id: T; label: string }[]; onChange: (id: T) => void }) {
  return (
    <div className={SEGMENTED} role="group" aria-label={label}>
      {choices.map((choice) => (
        <button key={choice.id} type="button" aria-pressed={value === choice.id} className={value === choice.id ? "active" : ""} onClick={() => onChange(choice.id)}>
          {choice.label}
        </button>
      ))}
    </div>
  );
}

export function ExperimentsClimb({
  measured,
  onOpen,
  onOpenLogs,
  onMetric,
}: {
  measured: Climb;
  onOpen: (experiment: LocalExperiment, intent: TabOpenIntent) => void;
  onOpenLogs: (experiment: LocalExperiment, runId: string, intent: TabOpenIntent) => void;
  onMetric: (metric: MainMetric | null) => void;
}) {
  const { label, spec, better, readings, missing, total } = measured;
  const [chosenAxis, setAxis] = useStored(AXIS_KEY, savedAxis);
  const axis = chosenAxis ?? "experiment";
  const projectId = readings.at(0)?.experiment.projectId ?? "";
  const rangeKey = RANGE_KEY + projectId;
  const valueRangeKey = `${VALUE_RANGE_KEY}${projectId}:${label}`;
  const [savedShown, saveShown] = useStored(rangeKey, savedRange);
  const range: ShownRange = savedShown ?? ALL_SHOWN;
  const setRange = (next: ShownRange) => saveShown(showsAll(next) ? null : next);
  const [zoomed, setValueRange] = useStored(valueRangeKey, savedValueRange);
  const zoomScope = `${rangeKey}\n${valueRangeKey}`;
  const [zoomPast, setZoomPast] = useState<{ scope: string; steps: { range: ShownRange; valueRange: ValueRange | null }[] }>({ scope: zoomScope, steps: [] });
  const zoomHistory = zoomPast.scope === zoomScope ? zoomPast.steps : [];
  const setZoomHistory = (steps: typeof zoomHistory) => setZoomPast({ scope: zoomScope, steps });
  const [brush, setBrush] = useState<{ along: "x" | "y"; a: number; b: number } | null>(null);
  const drag = useRef<{ x: number; y: number; left: number; top: number; along: "x" | "y" | null } | null>(null);
  const clipId = useId();
  const listBox = useRef<HTMLDivElement>(null);
  const [listHeight, resizeList] = useStored(LIST_HEIGHT_KEY, savedHeight);
  const points = useMemo(() => climb(readings, better), [readings, better]);
  const [boxRef, { width, height }] = useBoxSize<HTMLDivElement>();
  const [hoverId, setHoverId] = useState<string | null>(null);
  const [focusId, setFocusId] = useState<string | null>(null);
  const percent = new Intl.NumberFormat(getLocale(), { style: "percent", signDisplay: "exceptZero", maximumFractionDigits: 2 });

  const kept = points.filter((point) => point.kept);
  const baseline = kept.at(0);
  const best = kept.at(-1);
  const rows = [...points.map((point) => ({ ordinal: point.ordinal, point, entry: null })), ...missing.map((entry) => ({ ordinal: entry.ordinal, point: null, entry }))].sort((a, b) => b.ordinal - a.ordinal);
  const liveCount = points.filter((point) => point.live || point.rerun).length + missing.filter((entry) => entry.run && runActive(entry.run.status)).length;
  const loadingCount = points.filter((point) => point.tentative).length;
  const fmt = (value: number) => ltr(plain(spec, value));
  const unsigned = { ...spec, sign: undefined };
  const signed = (value: number) => `${value < 0 ? "−" : "+"}${plain(unsigned, Math.abs(value))}`;
  const sinceBaseline = (value: number) => (baseline && baseline.value !== 0 ? (value - baseline.value) / Math.abs(baseline.value) : null);
  const gain = (point: Measured) => point.delta;
  const hover = (point: Measured) => (on: boolean) => setHoverId(on ? point.experiment.id : null);
  const focus = (point: Measured) => (on: boolean) => setFocusId(on ? point.experiment.id : null);

  const from = Math.min(Math.max(range.from ?? 1, 1), total);
  const to = Math.min(Math.max(range.to ?? total, from), total);
  const { since, until } = range;
  const shown = points.filter((point) => point.ordinal >= from && point.ordinal <= to && (since === null || until === null || (point.at >= since && point.at <= until)));
  const shownWon = shown.filter((point) => point.won);
  const before = kept.filter((point) => point.ordinal < from || (since !== null && point.ordinal <= to && point.at < since)).at(-1);
  const scaled = shown.length > 0 ? shown : points;
  const innerHeight = Math.max(0, height - MARGIN.top - MARGIN.bottom);
  const values = [...scaled, ...(before && shown.length > 0 ? [before] : [])].map((point) => point.value);
  const lo = Math.min(...values);
  const hi = Math.max(...values);
  const pad = (hi - lo) * 0.06 || Math.abs(hi) * 0.01 || 0.5;
  const [yLo, yHi] = zoomed ? [zoomed.lo, zoomed.hi] : [lo - pad, hi + pad];
  const remember = () => setZoomHistory([...zoomHistory, { range, valueRange: zoomed }]);
  const outsideCount = zoomed ? shown.filter((point) => point.value < yLo || point.value > yHi).length : 0;
  const showAll = () => {
    remember();
    setRange(ALL_SHOWN);
    setValueRange(null);
  };
  useHotkey("Mod+Z", () => {
    const last = zoomHistory.at(-1);
    if (!last) return;
    setZoomHistory(zoomHistory.slice(0, -1));
    setRange(last.range);
    setValueRange(last.valueRange);
  }, { enabled: zoomHistory.length > 0, ignoreInputs: true, conflictBehavior: "allow" });
  const yTicks = ticks(yLo, yHi, Math.max(2, Math.floor(innerHeight / Y_TICK_SPACING))).filter((tick) => tick >= yLo && tick <= yHi);
  const scale = spec.scale ?? 1;
  const tickStep = yTicks.length > 1 ? Math.abs((yTicks[1] - yTicks[0]) * scale) : 0;
  const tickDigits = tickStep > 0 ? Math.min(20, Math.max(0, -Math.floor(Math.log10(tickStep) + 1e-9))) : 3;
  const tickFormat = new Intl.NumberFormat(getLocale(), {
    minimumFractionDigits: tickDigits,
    maximumFractionDigits: tickDigits,
    ...(spec.unit === "%" ? { style: "unit", unit: "percent" } : {}),
  });
  const tickText = (tick: number) => tickFormat.format(tick * scale);
  const start = MARGIN.start + Math.max(0, ...yTicks.map((tick) => tickText(tick).length)) * CHAR_WIDTH + 12;
  const innerWidth = Math.max(0, width - start - MARGIN.end);
  const times = scaled.map((point) => point.at);
  const [firstAt, lastAt] = since !== null && until !== null ? [since, until] : [Math.min(...times), Math.max(Math.max(...times), Math.min(...times) + 60_000)];
  const xPad = axis !== "time" ? 0.3 : since !== null ? 0 : (lastAt - firstAt) * 0.02;
  const [xLo, xHi] = axis === "time" ? [firstAt - xPad, lastAt + xPad] : [from - xPad, Math.max(to, from + 1) + xPad];
  const xOf = (point: Measured) => (axis === "time" ? point.at : point.ordinal);
  const xAt = (value: number) => start + ((value - xLo) / (xHi - xLo)) * innerWidth;
  const x = (point: Measured) => xAt(xOf(point));
  const y = (value: number) => MARGIN.top + (1 - (value - yLo) / (yHi - yLo)) * innerHeight;
  const timeFormat = new Intl.DateTimeFormat(getLocale(), lastAt - firstAt < 86_400_000 ? { hour: "numeric", minute: "2-digit" } : { month: "short", day: "numeric", hour: "numeric" });
  const timeSteps = Math.max(2, Math.floor(innerWidth / TIME_TICK_SPACING));
  const xLabel = (tick: number) => (axis === "time" ? timeFormat.format(tick) : fmtNumber(tick));
  const xTicks = (axis === "time"
    ? Array.from({ length: timeSteps + 1 }, (_, index) => firstAt + ((lastAt - firstAt) * index) / timeSteps)
    : ticks(from, Math.max(to, from + 1), Math.max(2, Math.floor(innerWidth / X_TICK_SPACING))).filter((tick) => Number.isInteger(tick) && tick >= from && tick <= Math.max(to, from + 1))
  ).filter((tick, index, all) => index === 0 || xLabel(tick) !== xLabel(all[index - 1]));

  const stairPoints: Measured[] = [];
  for (const point of shown.filter((candidate) => candidate.run.status === "done").sort((a, b) => x(a) - x(b))) {
    const last = stairPoints.at(-1) ?? before;
    if (!last || (better === "lower" ? point.value < last.value : point.value > last.value)) stairPoints.push(point);
  }
  const stair = stairPoints.length === 0 && !(before && shown.length > 0)
    ? null
    : `${before && shown.length > 0 ? `M${xAt(xLo)} ${y(before.value)} ` : ""}${stairPoints.map((point, index) => (index === 0 && !before ? `M${x(point)} ${y(point.value)}` : `H${x(point)} V${y(point.value)}`)).join(" ")} H${xAt(xHi)}`;
  const labels: { point: Measured; text: string; delta: string; left: number; base: number; right: number }[] = [];
  const biggest = shownWon
    .filter((point) => point.delta !== null)
    .sort((a, b) => Math.abs(gain(b) ?? 0) - Math.abs(gain(a) ?? 0))
    .slice(0, LABEL_COUNT);
  for (const point of biggest) {
    const title = titleOf(point.experiment);
    const delta = signed(gain(point) ?? 0);
    const left = x(point) + LABEL_GAP;
    const base = y(point.value) - LABEL_GAP;
    const room = Math.min(LABEL_MAX, start + innerWidth - left) - (delta.length + 1) * CHAR_WIDTH;
    const chars = Math.floor(room / CHAR_WIDTH);
    if (chars < 12) continue;
    const text = title.length > chars ? `${title.slice(0, chars - 1)}…` : title;
    const right = left + (text.length + delta.length + 1) * CHAR_WIDTH;
    if (labels.some((placed) => left < placed.right + 6 && placed.left < right + 6 && Math.abs(placed.base - base) < 15)) continue;
    labels.push({ point, text, delta, left, base, right });
  }

  const hovered = shown.find((point) => point.experiment.id === (hoverId ?? focusId)) ?? null;
  const step = (event: KeyboardEvent<HTMLDivElement>) => {
    const order = [...shown].sort((a, b) => x(a) - x(b));
    const at = order.findIndex((point) => point.experiment.id === focusId);
    const keys: Record<string, number> = { ArrowRight: at + 1, ArrowLeft: at - 1, Home: 0, End: order.length - 1 };
    if (event.key in keys) {
      event.preventDefault();
      const next = order.at(Math.min(order.length - 1, Math.max(0, at < 0 && event.key === "ArrowLeft" ? order.length - 1 : keys[event.key])));
      setHoverId(null);
      setFocusId(next?.experiment.id ?? null);
    } else if (event.key === "Escape" && (!showsAll(range) || zoomed)) {
      event.preventDefault();
      event.stopPropagation();
      showAll();
    } else if ((event.key === "Enter" || event.key === " ") && hovered) {
      event.preventDefault();
      onOpen(hovered.experiment, event.key === "Enter" && (event.metaKey || event.ctrlKey) ? "keepOpen" : "preview");
    }
  };
  const pointAt = (clientX: number, clientY: number, box: DOMRect) => {
    let found: Measured | null = null;
    let distance = HOVER_RADIUS;
    for (const point of shown) {
      if (point.value < yLo || point.value > yHi) continue;
      const d = Math.hypot(x(point) - (clientX - box.left), y(point.value) - (clientY - box.top));
      if (d < distance) {
        distance = d;
        found = point;
      }
    }
    return found;
  };
  const openAt = (event: MouseEvent<HTMLDivElement>, intent: TabOpenIntent) => {
    const point = pointAt(event.clientX, event.clientY, event.currentTarget.getBoundingClientRect());
    if (point) onOpen(point.experiment, intent);
  };
  const zoomTo = (a: number, b: number) => {
    const valueAt = (px: number) => xLo + ((px - start) / (innerWidth || 1)) * (xHi - xLo);
    const [lo, hi] = [valueAt(Math.min(a, b)), valueAt(Math.max(a, b))];
    const byX = [...shown].sort((a, b) => xOf(a) - xOf(b));
    const inside = byX.filter((point) => xOf(point) >= lo && xOf(point) <= hi);
    const around = [...byX.filter((point) => xOf(point) < lo).slice(-1), ...byX.filter((point) => xOf(point) > hi).slice(0, 1)];
    if (inside.length === 0 && around.length === 0) return;
    const next = axis === "time"
      ? { ...range, since: inside.length > 0 ? lo : Math.min(...around.map(xOf)), until: inside.length > 0 ? hi : Math.max(...around.map(xOf)) }
      : inside.length > 0
        ? { ...range, from: Math.max(from, Math.ceil(lo)), to: Math.min(to, Math.floor(hi)) }
        : { ...range, from: Math.min(...around.map(xOf)), to: Math.max(...around.map(xOf)) };
    if (next.until !== null && next.since !== null && next.until <= next.since) return;
    if (next.from === from && next.to === to && next.since === since && next.until === until) return;
    remember();
    setRange({ ...next, from: next.from === 1 ? null : next.from, to: next.to === total ? null : next.to });
  };
  const zoomValuesTo = (a: number, b: number) => {
    const valueAt = (px: number) => yLo + (1 - (px - MARGIN.top) / (innerHeight || 1)) * (yHi - yLo);
    const [low, high] = [valueAt(Math.max(a, b)), valueAt(Math.min(a, b))];
    if (high > low) remember();
    if (high > low) setValueRange({ lo: low, hi: high });
  };
  const brushTo = (clientX: number, clientY: number) => {
    const { current } = drag;
    if (!current) return null;
    if (!current.along) {
      const [dx, dy] = [Math.abs(clientX - current.x), Math.abs(clientY - current.y)];
      if (Math.max(dx, dy) < 5) return null;
      current.along = dy > dx ? "y" : "x";
    }
    if (current.along === "x") {
      const clamp = (px: number) => Math.min(Math.max(px - current.left, start), start + innerWidth);
      return { along: "x" as const, a: clamp(current.x), b: clamp(clientX) };
    }
    const clamp = (px: number) => Math.min(Math.max(px - current.top, MARGIN.top), MARGIN.top + innerHeight);
    return { along: "y" as const, a: clamp(current.y), b: clamp(clientY) };
  };
  const axisLabel = axis === "time" ? m.experiments_climb_axis_time() : m.experiments_climb_axis();

  type ListRow = (typeof rows)[number];
  const experimentOf = (row: ListRow) => (row.entry ? row.entry.experiment : row.point.experiment);
  const openRow = (row: ListRow) => (intent: TabOpenIntent) => {
    if (row.entry?.run) onOpenLogs(row.entry.experiment, row.entry.run.id, intent);
    else onOpen(experimentOf(row), intent);
  };
  const settled = (row: ListRow) => (row.point && !row.point.live && !row.point.tentative ? row.point : null);
  const stepOf = (row: ListRow) => {
    const point = settled(row);
    return point ? gain(point) : null;
  };
  const changeOf = (row: ListRow) => {
    const point = settled(row);
    return point && point !== baseline ? sinceBaseline(point.value) : null;
  };
  const quiet = (text: string) => ({ text, node: <span className="text-ink-subtext">{text}</span> });
  const statusOf = ({ point, entry }: ListRow): { text: string; node: ReactNode } => {
    if (entry) {
      if (!entry.run) return quiet(m.experiments_climb_not_run());
      if (entry.unavailable) return quiet(m.experiments_climb_result_unavailable());
      return { text: entry.run.status, node: <StatusBadge {...runDisplay(entry.run)} className="text-xs" /> };
    }
    if (point.live) return { text: point.run.status, node: <StatusBadge {...runDisplay(point.run)} className="text-xs" /> };
    if (point.tentative) return quiet(m.experiments_climb_loading());
    if (point === baseline && point.ownGain === null) return quiet(m.experiments_climb_baseline());
    if (point.won) return { text: m.experiments_climb_legend_kept(), node: <span className="text-ink-green">{m.experiments_climb_legend_kept()}</span> };
    return quiet(m.experiments_climb_legend_discarded());
  };
  const columns: DataColumn<ListRow>[] = [
    { id: "ordinal", label: "#", sort: (row) => row.ordinal, end: true, className: "w-10", cellClassName: "tabular-nums text-ink-subtext", cell: (row) => fmtNumber(row.ordinal) },
    {
      id: "experiment",
      label: m.experiments_climb_axis(),
      sort: (row) => titleOf(experimentOf(row)),
      className: "w-2/5",
      cellClassName: "max-w-0",
      cell: (row) => {
        const { point } = row;
        return (
          <button
            type="button"
            data-keyboard-item
            dir="auto"
            className="block w-full truncate text-start text-text focus-visible:outline-2 focus-visible:outline-solid focus-visible:outline-focus focus-visible:outline-offset-2"
            onFocus={point ? () => focus(point)(true) : undefined}
            onBlur={point ? () => focus(point)(false) : undefined}
            {...tabOpenGestureHandlers<HTMLButtonElement>(openRow(row), { stopPropagation: true })}
          >
            {titleOf(experimentOf(row))}
          </button>
        );
      },
    },
    { id: "status", label: m.experiments_climb_col_status(), sort: (row) => statusOf(row).text, cellClassName: "truncate", cell: (row) => statusOf(row).node },
    { id: "value", label, head: label.replace(/\s*[([].*$/, "") || label, sort: (row) => row.point?.value, end: true, className: "max-w-48", cellClassName: "tabular-nums text-text", cell: (row) => (row.point ? fmt(row.point.value) : "") },
    {
      id: "gain",
      label: m.experiments_climb_col_gain(),
      sort: stepOf,
      end: true,
      cellClassName: "tabular-nums",
      cell: (row) => {
        const step = stepOf(row);
        return step === null ? "" : <span className={row.point?.won ? "text-ink-green" : "text-ink-subtext"}>{ltr(signed(step))}</span>;
      },
    },
    {
      id: "change",
      label: m.experiments_climb_col_total(),
      sort: changeOf,
      end: true,
      cellClassName: "tabular-nums text-ink-subtext",
      cell: (row) => {
        const change = changeOf(row);
        return change === null ? "" : ltr(percent.format(change));
      },
    },
  ];
  return (
    <div className="absolute inset-0 flex flex-col bg-background">
      <div className="flex flex-col gap-3 px-5 pt-4 pb-1">
        <div className="flex min-w-0 flex-wrap items-center justify-between gap-x-6 gap-y-1">
          <div className="flex min-w-0 items-center gap-1">
            <h2 dir="auto" className="m-0 truncate text-base font-semibold text-text">{label}</h2>
            <MainMetricMenu metric={measured.metric} options={measured.options} onChange={onMetric} />
          </div>
          <Choices
            label={m.experiments_climb_axis_choice()}
            value={axis}
            onChange={setAxis}
            choices={[{ id: "experiment", label: m.experiments_climb_axis() }, { id: "time", label: m.experiments_climb_axis_time() }]}
          />
        </div>
        <p role="status" className="m-0 flex min-h-6 items-center gap-4 text-xs text-ink-subtext">
          {liveCount > 0 && <span>{m.experiments_climb_running()} <span className="tabular-nums text-text">{fmtNumber(liveCount)}</span></span>}
          {loadingCount > 0 && <span>{m.experiments_climb_loading()} <span className="tabular-nums text-text">{fmtNumber(loadingCount)}</span></span>}
          {outsideCount > 0 && <span>{m.experiments_climb_outside_zoom()} <span className="tabular-nums text-text">{fmtNumber(outsideCount)}</span></span>}
          {(!showsAll(range) || zoomed) && <Button type="button" size="small" className="ms-auto" onClick={showAll}>{m.experiments_climb_range_reset()}</Button>}
        </p>
      </div>
      <div
        ref={boxRef}
        dir="ltr"
        className={`relative min-h-40 flex-1 focus-visible:outline-2 focus-visible:outline-solid focus-visible:outline-focus focus-visible:-outline-offset-2 ${hovered ? "cursor-pointer" : "cursor-crosshair"} touch-none select-none`}
        tabIndex={0}
        role="group"
        aria-label={axis === "time" ? m.experiments_climb_chart_label_time({ label }) : m.experiments_climb_chart_label({ label })}
        aria-keyshortcuts="ArrowLeft ArrowRight Home End Enter Meta+Z Control+Z"
        onKeyDown={step}
        onBlur={() => setFocusId(null)}
        onMouseMove={(event) => setHoverId(pointAt(event.clientX, event.clientY, event.currentTarget.getBoundingClientRect())?.experiment.id ?? null)}
        onMouseLeave={() => setHoverId(null)}
        onPointerDown={(event) => {
          if (event.button !== 0) return;
          const box = event.currentTarget.getBoundingClientRect();
          drag.current = { x: event.clientX, y: event.clientY, left: box.left, top: box.top, along: null };
        }}
        onPointerMove={(event) => {
          const next = brushTo(event.clientX, event.clientY);
          if (!next) return;
          if (!event.currentTarget.hasPointerCapture(event.pointerId)) event.currentTarget.setPointerCapture(event.pointerId);
          setBrush(next);
        }}
        onPointerUp={(event) => {
          const done = brushTo(event.clientX, event.clientY);
          if (done?.along === "x") zoomTo(done.a, done.b);
          else if (done) zoomValuesTo(done.a, done.b);
          setBrush(null);
        }}
        onPointerCancel={() => {
          drag.current = null;
          setBrush(null);
        }}
        onClick={(event) => {
          const moved = drag.current?.along;
          drag.current = null;
          if (!moved) openAt(event, "preview");
        }}
        onDoubleClick={(event) => {
          if (pointAt(event.clientX, event.clientY, event.currentTarget.getBoundingClientRect())) openAt(event, "keepOpen");
          else showAll();
        }}
      >
        {width > 0 && height > 0 && (
          <svg width={width} height={height} aria-hidden="true" className="absolute inset-0 overflow-visible text-xs">
            {yTicks.map((tick) => (
              <g key={tick}>
                <line x1={start} x2={start + innerWidth} y1={y(tick)} y2={y(tick)} stroke="var(--border-variant)" shapeRendering="crispEdges" />
                <line x1={start - TICK} x2={start} y1={y(tick)} y2={y(tick)} stroke="var(--subtext)" shapeRendering="crispEdges" />
                <text x={MARGIN.start} y={y(tick) + 4} className="fill-ink-subtext tabular-nums">{ltr(tickText(tick))}</text>
              </g>
            ))}
            {xTicks.map((tick) => (
              <line key={tick} x1={xAt(tick)} x2={xAt(tick)} y1={MARGIN.top} y2={MARGIN.top + innerHeight + TICK} stroke="var(--border-variant)" shapeRendering="crispEdges" />
            ))}
            <path d={`M${start} ${MARGIN.top} V${MARGIN.top + innerHeight} H${start + innerWidth}`} fill="none" stroke="var(--subtext)" shapeRendering="crispEdges" />
            {xTicks.map((tick) => (
              <g key={tick}>
                <line x1={xAt(tick)} x2={xAt(tick)} y1={MARGIN.top + innerHeight} y2={MARGIN.top + innerHeight + TICK} stroke="var(--subtext)" shapeRendering="crispEdges" />
                <text x={xAt(tick)} y={MARGIN.top + innerHeight + LINE - 2} textAnchor="middle" className="fill-ink-subtext tabular-nums">{xLabel(tick)}</text>
              </g>
            ))}
            <text x={start + innerWidth / 2} y={MARGIN.top + innerHeight + LINE * 2 - 2} textAnchor="middle" className="fill-ink-subtext">{axisLabel}</text>
            {brush?.along === "x" && (
              <g>
                <rect x={Math.min(brush.a, brush.b)} y={MARGIN.top} width={Math.abs(brush.b - brush.a)} height={innerHeight} fill="var(--mark-blue)" fillOpacity="0.12" />
                <line x1={brush.a} x2={brush.a} y1={MARGIN.top} y2={MARGIN.top + innerHeight} stroke="var(--mark-blue)" shapeRendering="crispEdges" />
                <line x1={brush.b} x2={brush.b} y1={MARGIN.top} y2={MARGIN.top + innerHeight} stroke="var(--mark-blue)" shapeRendering="crispEdges" />
              </g>
            )}
            {brush?.along === "y" && (
              <g>
                <rect x={start} y={Math.min(brush.a, brush.b)} width={innerWidth} height={Math.abs(brush.b - brush.a)} fill="var(--mark-blue)" fillOpacity="0.12" />
                <line x1={start} x2={start + innerWidth} y1={brush.a} y2={brush.a} stroke="var(--mark-blue)" shapeRendering="crispEdges" />
                <line x1={start} x2={start + innerWidth} y1={brush.b} y2={brush.b} stroke="var(--mark-blue)" shapeRendering="crispEdges" />
              </g>
            )}
            {zoomed && <clipPath id={clipId}><rect x={start} y={MARGIN.top} width={innerWidth} height={innerHeight} /></clipPath>}
            <g clipPath={zoomed ? `url(#${clipId})` : undefined}>
            {stair && <path d={stair} fill="none" stroke="var(--mark-green)" strokeWidth="1.75" />}
            {shown.filter((point) => !point.won && !point.live).map((point) => (
              <circle key={point.experiment.id} cx={x(point)} cy={y(point.value)} r={point === hovered ? 4.5 : 3} fill={point === hovered ? "var(--text)" : "var(--subtext)"} />
            ))}
            {shown.filter((point) => point.live).map((point) => (
              <circle key={point.experiment.id} cx={x(point)} cy={y(point.value)} r={point === hovered ? 5.5 : 4.5} fill="var(--base)" stroke="var(--mark-blue)" strokeWidth="1.75" strokeDasharray="2.5 1.5" className="motion-safe:animate-[or-pulse_1.2s_ease-in-out_infinite]" />
            ))}
            {labels.map(({ point, text, delta, left, base }) => (
              <text key={point.experiment.id} x={left} y={base} stroke="var(--base)" strokeWidth="3" strokeLinejoin="round" paintOrder="stroke" className="pointer-events-none fill-ink-green">
                {text}
                <tspan dx="6" className="fill-ink-subtext tabular-nums">{ltr(delta)}</tspan>
              </text>
            ))}
            {best && shown.includes(best) && <circle cx={x(best)} cy={y(best.value)} r={9} fill="var(--mark-green)" fillOpacity="0.15" stroke="var(--mark-green)" strokeWidth="1.5" />}
            {shownWon.map((point) => (
              <circle key={point.experiment.id} cx={x(point)} cy={y(point.value)} r={point === hovered ? 5 : 3.5} fill="var(--mark-green)" stroke="var(--base)" />
            ))}
            {shown.filter((point) => point.rerun).map((point) => (
              <circle key={point.experiment.id} cx={x(point)} cy={y(point.value)} r={7.5} fill="none" stroke="var(--mark-blue)" strokeWidth="1.5" strokeDasharray="2.5 1.5" className="motion-safe:animate-[or-pulse_1.2s_ease-in-out_infinite]" />
            ))}
            </g>
          </svg>
        )}
        <p aria-live="polite" className="sr-only">{focusId && hovered ? `${m.experiments_climb_number({ number: fmtNumber(hovered.ordinal) })}, ${titleOf(hovered.experiment)}, ${plain(spec, hovered.value)}` : ""}</p>
        {hovered && <ClimbReadout point={hovered} at={{ x: x(hovered), y: y(hovered.value) }} box={{ width, height }} spec={spec} />}
      </div>
      <div className="flex shrink-0 flex-wrap justify-center gap-x-5 gap-y-1 px-5 pb-3 text-xs text-ink-subtext">
        {best && (
          <span className="inline-flex items-center gap-1.5">
            <svg width="16" height="8" aria-hidden="true"><line x1="0" x2="16" y1="4" y2="4" stroke="var(--mark-green)" strokeWidth="1.75" /></svg>
            {m.experiments_climb_legend_best()}
            <span className="font-semibold tabular-nums text-ink-green">{fmt(best.value)}</span>
          </span>
        )}
        <span className="inline-flex items-center gap-1.5">
          <svg width="8" height="8" aria-hidden="true"><circle cx="4" cy="4" r="3.5" fill="var(--mark-green)" /></svg>
          {m.experiments_climb_legend_kept()}
        </span>
        <span className="inline-flex items-center gap-1.5">
          <svg width="8" height="8" aria-hidden="true"><circle cx="4" cy="4" r="3" fill="var(--subtext)" /></svg>
          {m.experiments_climb_legend_discarded()}
        </span>
        {liveCount > 0 && (
          <span className="inline-flex items-center gap-1.5">
            <svg width="10" height="10" aria-hidden="true"><circle cx="5" cy="5" r="4" fill="none" stroke="var(--mark-blue)" strokeWidth="1.5" strokeDasharray="2.5 1.5" /></svg>
            {m.experiments_climb_running()}
          </span>
        )}
      </div>
      <div
        ref={listBox}
        className={`relative flex min-h-0 flex-col border-t border-divider-subtle ${listHeight === null ? "max-h-[55%] shrink" : "max-h-[calc(100%-13rem)] flex-none"}`}
        style={listHeight === null ? undefined : { height: listHeight }}
      >
        <ResizeHandle
          label={m.app_drag_to_resize_panel()}
          height={listHeight}
          min={LIST_MIN_HEIGHT}
          measure={() => listBox.current?.offsetHeight ?? LIST_MIN_HEIGHT}
          onChange={resizeList}
        />
      <div className="min-h-0 flex-1 scroll-pt-8 overflow-auto" data-keyboard-list>
        <DataTable
          name="experiments-climb"
          label={m.experiments_climb_list_choice()}
          className="text-xs"
          headClassName="sticky top-0 bg-background text-ink-subtext"
          headRowClassName={HEAD_ROW}
          columns={columns}
          data={rows}
          rowKey={(row) => experimentOf(row).id}
          rowProps={(row) => {
            const { point } = row;
            return {
              className: `${BODY_ROW} ${point && point === hovered ? "bg-surface" : ""}`,
              onMouseEnter: point ? () => hover(point)(true) : undefined,
              onMouseLeave: point ? () => hover(point)(false) : undefined,
              onClick: () => openRow(row)("preview"),
              onDoubleClick: () => openRow(row)("keepOpen"),
            };
          }}
        />
      </div>
      </div>
    </div>
  );
}

function ClimbReadout({ point, at, box, spec }: { point: Measured; at: { x: number; y: number }; box: { width: number; height: number }; spec: SignalSpec }) {
  const ref = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const card = ref.current;
    if (!card) return;
    const { offsetWidth: w, offsetHeight: h } = card;
    const left = at.x > box.width / 2 ? at.x - w - 14 : at.x + 14;
    card.style.left = `${Math.max(8, Math.min(left, box.width - w - 8))}px`;
    card.style.top = `${Math.max(8, Math.min(at.y - 12, box.height - h - 8))}px`;
  }, [at.x, at.y, box.width, box.height, point]);
  let verdict: ReactNode = null;
  if (point.live) verdict = m.experiments_climb_still_running();
  else if (point.tentative) verdict = m.experiments_climb_loading();
  else if (point.ownGain !== null) verdict = <span className={point.won ? "text-ink-green" : undefined}>{m.experiments_climb_own_gain({ gain: ltr(plain({ ...spec, sign: undefined }, point.ownGain)) })}</span>;
  else if (point.kept && point.bestBefore === null) verdict = m.experiments_climb_baseline();
  else if (point.kept && point.bestBefore !== null) verdict = <span className="text-ink-green">{m.experiments_climb_new_best({ delta: ltr(plain({ ...spec, sign: undefined }, Math.abs(point.value - point.bestBefore))) })}</span>;
  else if (point.bestBefore !== null) verdict = m.experiments_climb_vs_best({ best: ltr(plain(spec, point.bestBefore)) });
  return (
    <div
      ref={ref}
      className="pointer-events-none absolute z-10 flex w-72 max-w-[calc(100%-1rem)] flex-col gap-1.5 rounded-md border border-border bg-background px-3 py-2.5 text-xs text-ink-subtext shadow-popover"
    >
      <span>{m.experiments_climb_number({ number: fmtNumber(point.ordinal) })}</span>
      <b dir="auto" className="line-clamp-2 font-medium text-text">{titleOf(point.experiment)}</b>
      <span className="flex items-baseline gap-2">
        <b className="text-sm font-medium tabular-nums text-text">{ltr(plain(spec, point.value))}</b>
        <span>{verdict}</span>
      </span>
      {point.experiment.description && <span dir="auto" className="line-clamp-3">{point.experiment.description}</span>}
      <span className="flex items-center gap-3">
        <StatusBadge {...runDisplay(point.run)} className="text-xs" />
        <RunTiming run={point.run} className="inline-flex text-xs" />
      </span>
    </div>
  );
}
