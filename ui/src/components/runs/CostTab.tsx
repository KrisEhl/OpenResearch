import { useState, type ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { fmtDuration, fmtTokens, timeAgo } from "@/api/api";
import type { CostFailure, CostGroup, CostTool } from "@/api/api.gen";
import { errorText } from "@/utils/errorText";
import { fmtNumber } from "@/utils/i18n";
import { getLocale } from "@/paraglide/runtime.js";
import { m } from "@/paraglide/messages.js";
import { useWorkspace } from "@/hooks/useWorkspace";
import { cn } from "@/components/ui/cn";
import { DataTable, SEGMENTED_CLASS_NAME, Spinner, type DataColumn } from "@/components/ui";

const LABEL = "m-0 text-xs font-semibold text-subtext";
const BOX = "shrink-0 overflow-x-auto rounded-lg border border-border";
const CELL = "px-3 py-2 align-top";
const HEAD = `${CELL} text-xs font-semibold text-subtext`;
const ROW = () => ({ className: "border-t border-border" });
const PERIODS = [1, 7, 30];

const SOURCES: Record<string, () => string> = {
  user: m.cost_src_user,
  swarm_headroom: m.cost_src_swarm_headroom,
  swarm_wake: m.cost_src_swarm_wake,
  swarm_checkin: m.cost_src_swarm_checkin,
  swarm_idle: m.cost_src_swarm_idle,
  swarm_kickoff: m.cost_src_swarm_kickoff,
  swarm_question: m.cost_src_swarm_question,
  swarm_switch: m.cost_src_swarm_switch,
  run_result: m.cost_src_run_result,
  run_flag: m.cost_src_run_flag,
  recovery: m.cost_src_recovery,
  compaction: m.cost_src_compaction,
  record: m.cost_proc_record,
  research: m.cost_proc_research,
  refused_record: m.cost_proc_refused_record,
  refused_learned: m.cost_proc_refused_learned,
  refused_metric: m.cost_proc_refused_metric,
  refused_other: m.cost_proc_refused_other,
};

const seconds = (millis: number) => m.cost_seconds({ value: new Intl.NumberFormat(getLocale(), { maximumFractionDigits: millis < 10_000 ? 1 : 0 }).format(millis / 1000) });
const time = (id: string, label: string, value: (tool: CostTool) => number): DataColumn<CostTool> =>
  ({ id, label, end: true, sort: value, className: HEAD, cellClassName: `${CELL} tabular-nums text-text`, cell: (tool) => tool.timed === 0 ? "" : seconds(value(tool)) });
const TIMES = [
  time("time", m.cost_col_time(), (tool) => tool.millis),
  time("average", m.cost_col_average(), (tool) => tool.timed === 0 ? 0 : tool.millis / tool.timed),
  time("slowest", m.cost_col_slowest(), (tool) => tool.slowestMillis),
];

const number = (value: number) => value === 0 ? "" : fmtNumber(value);

function groupColumns(first: string, name: (group: CostGroup) => string): DataColumn<CostGroup>[] {
  const count = (id: string, label: string, value: (group: CostGroup) => number, text: (value: number) => string = number): DataColumn<CostGroup> =>
    ({ id, label, end: true, sort: value, className: HEAD, cellClassName: `${CELL} tabular-nums text-text`, cell: (group) => text(value(group)) });
  return [
    { id: "name", label: first, sort: (group) => name(group).toLowerCase(), className: HEAD, cellClassName: `${CELL} text-text`, cell: (group) => <span dir="auto">{name(group)}</span> },
    count("turns", m.cost_col_turns(), (group) => group.turns),
    count("failed", m.cost_col_failed(), (group) => group.failed),
    count("retried", m.cost_col_retried(), (group) => group.retried),
    count("time", m.cost_col_time(), (group) => group.seconds, (seconds) => seconds === 0 ? "" : fmtDuration(seconds * 1000)),
    count("input", m.cost_col_input(), (group) => group.inputTokens, (tokens) => tokens === 0 ? "" : fmtTokens(tokens)),
    count("cached", m.cost_col_cached(), (group) => group.cachedTokens, (tokens) => tokens === 0 ? "" : fmtTokens(tokens)),
    count("uncached", m.cost_col_uncached(), (group) => Math.max(0, group.inputTokens - group.cachedTokens), (tokens) => tokens === 0 ? "" : fmtTokens(tokens)),
    count("output", m.cost_col_output(), (group) => group.outputTokens, (tokens) => tokens === 0 ? "" : fmtTokens(tokens)),
  ];
}

function Section({ title, hint, children }: { title: string; hint?: string; children: ReactNode }) {
  return (
    <section className="flex shrink-0 flex-col gap-2">
      <h2 className={LABEL}>{title}</h2>
      {hint && <p className="m-0 max-w-prose text-xs text-subtext">{hint}</p>}
      <div className={BOX}>{children}</div>
    </section>
  );
}

export function CostTab({ projectId }: { projectId: string }) {
  const { getProjectCostQuery } = useWorkspace().queries;
  const [days, setDays] = useState(7);
  const query = useQuery(getProjectCostQuery(projectId, days));
  const named = (group: CostGroup) => Object.hasOwn(SOURCES, group.key) ? SOURCES[group.key]() : group.label || m.cost_unknown();
  const report = query.data;
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-5 overflow-y-auto p-5">
      <div className={cn(SEGMENTED_CLASS_NAME, "flex shrink-0 self-start")} role="group" aria-label={m.cost_period()}>
        {PERIODS.map((period) => (
          <button key={period} type="button" aria-pressed={days === period} className={cn("justify-center", days === period && "active")} onClick={() => setDays(period)}>
            {period === 1 ? m.cost_period_day() : m.cost_period_days({ count: period })}
          </button>
        ))}
      </div>
      {query.isPending ? <Spinner /> : query.isError || !report ? (
        <div role="alert" className="text-sm text-subtext">{errorText(query.error)}</div>
      ) : report.total.turns === 0 ? (
        <p className="m-0 text-sm text-subtext">{m.cost_none()}</p>
      ) : (
        <>
          <Section title={m.cost_total()} hint={report.unplacedTokens > 0 ? m.cost_unplaced({ tokens: fmtTokens(report.unplacedTokens) }) : undefined}>
            <DataTable name="cost-total" label={m.cost_total()} className="text-sm" data={[report.total]} rowKey={(group) => group.key} rowProps={ROW} columns={groupColumns("", () => m.cost_all_chats()).map(({ sort: _, ...column }) => column)} />
          </Section>
          <Section title={m.cost_by_source()}>
            <DataTable name="cost-sources" label={m.cost_by_source()} className="text-sm" data={report.sources} rowKey={(group) => group.key} rowProps={ROW} columns={groupColumns(m.cost_col_source(), named)} />
          </Section>
          {report.process.length > 0 && (
            <Section title={m.cost_process()} hint={m.cost_process_hint()}>
              <DataTable name="cost-process" label={m.cost_process()} className="text-sm" data={report.process} rowKey={(group) => group.key} rowProps={ROW} columns={groupColumns(m.cost_col_step(), named)} />
            </Section>
          )}
          <Section title={m.cost_by_chat()}>
            <DataTable name="cost-chats" label={m.cost_by_chat()} className="text-sm" data={report.chats} rowKey={(group) => group.key} rowProps={ROW} columns={groupColumns(m.cost_col_chat(), (group) => group.label || m.chat_untitled())} />
          </Section>
          {report.models.length > 0 && (
            <Section title={m.cost_by_model()}>
              <DataTable name="cost-models" label={m.cost_by_model()} className="text-sm" data={report.models} rowKey={(group) => group.key} rowProps={ROW} columns={groupColumns(m.cost_col_model(), (group) => group.label || m.cost_unknown())} />
            </Section>
          )}
          {report.tools.length > 0 && (
            <Section title={m.cost_tools()}>
              <DataTable<CostTool>
                name="cost-tools"
                label={m.cost_tools()}
                className="text-sm"
                data={report.tools}
                rowKey={(tool) => tool.name}
                rowProps={ROW}
                columns={[
                  { id: "name", label: m.cost_col_tool(), sort: (tool) => tool.name.toLowerCase(), className: HEAD, cellClassName: `${CELL} text-text`, cell: (tool) => <span dir="ltr">{tool.name}</span> },
                  { id: "calls", label: m.cost_col_calls(), end: true, sort: (tool) => tool.calls, className: HEAD, cellClassName: `${CELL} tabular-nums text-text`, cell: (tool) => number(tool.calls) },
                  { id: "failed", label: m.cost_col_failed(), end: true, sort: (tool) => tool.failed, className: HEAD, cellClassName: `${CELL} tabular-nums text-text`, cell: (tool) => number(tool.failed) },
                  ...TIMES,
                ]}
              />
            </Section>
          )}
          {report.orx.length > 0 && (
            <Section title={m.cost_orx()} hint={m.cost_orx_hint()}>
              <DataTable<CostTool>
                name="cost-orx"
                label={m.cost_orx()}
                className="text-sm"
                data={report.orx}
                rowKey={(call) => call.name}
                rowProps={ROW}
                columns={[
                  { id: "name", label: m.cost_col_command(), sort: (call) => call.name, className: HEAD, cellClassName: `${CELL} text-text`, cell: (call) => <span dir="ltr">{call.name}</span> },
                  { id: "calls", label: m.cost_col_calls(), end: true, sort: (call) => call.calls, className: HEAD, cellClassName: `${CELL} tabular-nums text-text`, cell: (call) => number(call.calls) },
                  { id: "failed", label: m.cost_col_failed(), end: true, sort: (call) => call.failed, className: HEAD, cellClassName: `${CELL} tabular-nums text-text`, cell: (call) => number(call.failed) },
                  ...TIMES,
                ]}
              />
            </Section>
          )}
          {report.failures.length > 0 && (
            <Section title={m.cost_failures({ count: report.failures.length })}>
              <DataTable<CostFailure>
                name="cost-failures"
                label={m.cost_failures({ count: report.failures.length })}
                className="text-sm"
                data={report.failures}
                rowKey={(failure) => report.failures.indexOf(failure)}
                rowProps={ROW}
                columns={[
                  { id: "when", label: m.cost_col_when(), sort: (failure) => failure.at, className: HEAD, cellClassName: `${CELL} whitespace-nowrap text-subtext`, cell: (failure) => timeAgo(failure.at) },
                  { id: "chat", label: m.cost_col_chat(), sort: (failure) => failure.chat.toLowerCase(), className: HEAD, cellClassName: `${CELL} text-text`, cell: (failure) => <span dir="auto">{failure.chat || m.chat_untitled()}</span> },
                  { id: "kind", label: m.cost_col_kind(), sort: (failure) => failure.kind, className: HEAD, cellClassName: `${CELL} whitespace-nowrap text-subtext`, cell: (failure) => failure.kind === "turn" ? m.cost_kind_turn() : failure.kind === "orx" ? m.cost_kind_orx() : failure.kind === "retry" ? m.cost_kind_retry() : m.cost_kind_tool() },
                  { id: "what", label: m.cost_col_what(), className: HEAD, cellClassName: `${CELL} text-text`, cell: (failure) => <span dir="ltr" className="line-clamp-3 break-all font-mono text-xs" title={failure.what}>{failure.what}</span> },
                  { id: "error", label: m.cost_col_error(), className: HEAD, cellClassName: `${CELL} text-subtext`, cell: (failure) => <span dir="auto" className="line-clamp-4 break-words text-xs" title={failure.error}>{failure.error}</span> },
                ]}
              />
            </Section>
          )}
        </>
      )}
    </div>
  );
}
