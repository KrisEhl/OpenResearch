import { useState, type ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { ChevronRight } from "lucide-react";
import { useWorkspace } from "@/hooks/useWorkspace";
import { m } from "@/paraglide/messages.js";
import type { ResearchAssumption, ResearchFinding, ResearchQuestion, ResearchSource } from "@/api/api.gen";
import { errorText } from "@/utils/errorText";
import { Button, DataTable, Spinner, Textarea, useDataTable, type DataColumn } from "@/components/ui";

const LABEL = "m-0 text-xs font-semibold text-subtext";
const BOX = "shrink-0 overflow-hidden rounded-lg border border-border";
const CELL = "px-3 py-2 align-top text-start";
const HEAD = `${CELL} text-xs font-semibold text-subtext`;
const ROW = () => ({ className: "border-t border-border" });
const ranked = (text: string) => { const number = Number.parseFloat(text); return Number.isNaN(number) ? text.toLowerCase() : number; };

function Fold({ title, children, tone }: { title: ReactNode; children: ReactNode; tone?: "red" }) {
  return (
    <details className={`group border-b last:border-b-0 ${tone === "red" ? "border-accent-red-border" : "border-border"}`}>
      <summary className="flex cursor-pointer list-none items-start gap-2 px-3 py-2.5 text-sm text-text outline-none focus-visible:bg-surface [&::-webkit-details-marker]:hidden">
        <ChevronRight size={14} aria-hidden="true" className="mt-0.5 shrink-0 text-subtext transition-transform group-open:rotate-90 rtl:-scale-x-100 rtl:group-open:rotate-90" />
        <span dir="auto" className="min-w-0">{title}</span>
      </summary>
      <div className="flex flex-col gap-2 px-3 pb-3 ps-8 text-sm text-subtext">{children}</div>
    </details>
  );
}

function Finding({ finding, reason }: { finding: ResearchFinding; reason?: string }) {
  return (
    <li className="flex flex-col gap-1">
      <span dir="auto" className="text-text"><span className="text-subtext">{finding.id}</span> {finding.text}</span>
      {finding.body && <span dir="auto">{finding.body}</span>}
      {finding.replacedBy && <span dir="auto">{m.findings_replaced_by({ id: finding.replacedBy })}{reason && ` · ${reason}`}</span>}
      {finding.withdrawn != null && <span dir="auto">{m.findings_withdrawn({ reason: finding.withdrawn })}</span>}
      {finding.restsOn.length > 0 && <span dir="auto" className="text-xs">{m.findings_rests_on({ list: finding.restsOn.join(", ") })}</span>}
    </li>
  );
}

function Answer({ question, onAnswer }: { question: ResearchQuestion; onAnswer?: (text: string) => Promise<void> }) {
  const [text, setText] = useState("");
  const [state, setState] = useState<"idle" | "sending" | "sent">("idle");
  const [error, setError] = useState<string | null>(null);
  if (!onAnswer) return <p className="m-0">{m.findings_answer_no_chat()}</p>;
  if (state === "sent") return <p role="status" className="m-0 text-text">{m.findings_answer_sent()}</p>;
  const send = (answer: string) => {
    setState("sending");
    setError(null);
    onAnswer(`About ${question.id} in the research record ("${question.text}"): ${answer}\n\nRecord this in research.md, take ${question.id} out of "Waiting on you", and update what depends on it.`)
      .then(() => setState("sent"), (reason: unknown) => { setState("idle"); setError(errorText(reason)); });
  };
  return (
    <form className="flex flex-col gap-2" onSubmit={(event) => { event.preventDefault(); if (text.trim()) send(text.trim()); }}>
      <Textarea dir="auto" rows={2} value={text} onChange={(event) => setText(event.target.value)} aria-label={m.findings_answer_label()} placeholder={m.findings_answer_label()} className="rounded-md border border-border bg-background px-2.5 py-1.5 text-sm" />
      <div className="flex flex-wrap gap-2">
        <Button type="submit" size="small" variant="primary" disabled={state === "sending" || !text.trim()}>{m.findings_answer_send()}</Button>
        {question.meanwhile && <Button type="button" size="small" disabled={state === "sending"} onClick={() => send(`I agree with what you assumed: ${question.meanwhile}`)}>{m.findings_answer_accept()}</Button>}
      </div>
      {error && <p role="alert" className="m-0 text-accent-red">{error}</p>}
    </form>
  );
}

const ASSUMPTION_COLUMNS = (): DataColumn<ResearchAssumption>[] => [
  { id: "text", label: m.findings_assumes(), sort: (row) => row.text.toLowerCase(), className: HEAD, cellClassName: `${CELL} text-text`, cell: (row) => <span dir="auto">{row.text}</span> },
  { id: "basedOn", label: m.findings_based_on(), sort: (row) => row.basedOn.toLowerCase(), className: HEAD, cellClassName: `${CELL} text-subtext`, cell: (row) => <span dir="auto">{row.basedOn}</span> },
  { id: "ifWrong", label: m.findings_if_wrong(), sort: (row) => row.ifWrong.toLowerCase(), className: HEAD, cellClassName: `${CELL} text-subtext`, cell: (row) => <span dir="auto">{row.ifWrong}</span> },
];

function Sources({ sources }: { sources: ResearchSource[] }) {
  const { rows, tableProps, colgroup, headRow } = useDataTable({
    name: "findings-sources",
    data: sources,
    columns: [
      { id: "name", label: m.findings_source(), sort: (row: ResearchSource) => row.name.toLowerCase(), className: HEAD },
      { id: "took", label: m.findings_took(), sort: (row: ResearchSource) => row.took.toLowerCase(), className: HEAD },
      { id: "read", label: m.findings_read(), className: HEAD },
    ],
  });
  const groups = [
    ["full", m.findings_read_full],
    ["parts", m.findings_read_parts],
    ["abstract", m.findings_read_abstract],
    ["summary", m.findings_read_summary],
    ["unknown", m.findings_read_unknown],
  ] as const;
  return (
    <table aria-label={m.findings_sources()} className={`w-full border-collapse text-sm ${tableProps.className ?? ""}`} style={tableProps.style}>
      {colgroup}
      <thead>{headRow}</thead>
      {groups.map(([kind, label]) => {
        const group = rows.filter((source) => depth(source) === kind);
        if (group.length === 0) return null;
        return (
          <tbody key={kind}>
            <tr className="border-t border-border bg-surface"><th scope="colgroup" colSpan={3} className={HEAD}>{label({ count: group.length })}</th></tr>
            {group.map((source) => (
              <tr key={source.id} className="border-t border-border">
                <td className={`${CELL} text-text`}>
                  {source.link
                    ? <a dir="auto" href={source.link} target="_blank" rel="noreferrer" className="text-text underline">{source.name}</a>
                    : <span dir="auto">{source.name}</span>}
                  {source.foundBy && <span dir="auto" className="mt-1 block text-xs text-subtext">{m.findings_found_by({ term: source.foundBy })}</span>}
                </td>
                <td dir="auto" className={`${CELL} text-subtext`}>{source.took}</td>
                <td dir="auto" className={`${CELL} text-subtext`}>{source.read}</td>
              </tr>
            ))}
          </tbody>
        );
      })}
    </table>
  );
}

const depth = (source: ResearchSource) => {
  const read = source.read.toLowerCase();
  return ["full", "parts", "abstract", "summary"].find((kind) => read.startsWith(kind)) ?? "unknown";
};

export function FindingsTab({ projectId, onOpenFile, onAnswer }: { projectId: string; onOpenFile: (path: string) => void; onAnswer?: (text: string) => Promise<void> }) {
  const { getProjectResearchQuery } = useWorkspace().queries;
  const query = useQuery(getProjectResearchQuery(projectId));
  if (query.isPending) return <Spinner />;
  if (query.isError) return <div role="alert" className="p-6 text-sm text-subtext">{errorText(query.error)}</div>;
  const { research, path } = query.data;
  if (!research) {
    return (
      <div className="flex flex-col gap-2 p-6">
        <h2 className="m-0 text-base font-semibold text-text">{m.findings_empty_title()}</h2>
        <p className="m-0 max-w-prose text-sm text-subtext">{m.findings_empty_body()}</p>
      </div>
    );
  }
  const current = research.findings.filter((finding) => !finding.replacedBy && finding.withdrawn == null);
  const past = research.findings.filter((finding) => finding.replacedBy || finding.withdrawn != null);
  const summary = [
    [m.findings_goal(), research.goal],
    [m.findings_doing(), research.doing],
    [m.findings_stand(), research.stand],
  ];
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-5 overflow-y-auto p-5">
      <section aria-label={m.app_findings()} className="flex shrink-0 flex-col gap-3">
        {summary.map(([label, text]) => text && (
          <div key={label} className="flex flex-col gap-1">
            <h2 className={LABEL}>{label}</h2>
            <p dir="auto" className="m-0 max-w-prose text-base text-text">{text}</p>
          </div>
        ))}
        {research.results && (
          <div className={BOX}>
            <Fold title={m.findings_numbers()}>
              {research.results.measured && <p dir="auto" className="m-0">{research.results.measured}</p>}
              {research.results.rows.length > 0 && (
                <div className="overflow-x-auto">
                  <DataTable
                    name={`findings-results:${projectId}`}
                    label={m.findings_numbers()}
                    className="text-sm"
                    data={research.results.rows}
                    rowKey={(row) => research.results?.rows.indexOf(row) ?? 0}
                    rowProps={ROW}
                    columns={research.results.columns.map((column, at): DataColumn<string[]> => ({
                      id: String(at),
                      label: column,
                      sort: (row) => ranked(row[at] ?? ""),
                      className: HEAD,
                      cellClassName: `${CELL} text-text`,
                      cell: (row) => <span dir="auto">{row[at]}</span>,
                    }))}
                  />
                </div>
              )}
              {research.results.notes.map((note, at) => <p key={at} dir="auto" className="m-0">{note}</p>)}
            </Fold>
          </div>
        )}
      </section>

      {research.problems.length > 0 && (
        <section className={`${BOX} border-accent-amber bg-accent-amber-subtle`}>
          <Fold title={m.findings_problems({ count: research.problems.length })}>
            <ul className="m-0 flex list-none flex-col gap-1.5 p-0">
              {research.problems.map((problem, at) => <li key={at} dir="auto"><span className="text-text">{problem.place.replace(/^#+\s*/, "")}</span> {problem.message}</li>)}
            </ul>
          </Fold>
        </section>
      )}

      {research.waiting.length > 0 && (
        <section className={`${BOX} border-accent-red-border bg-accent-red-subtle`}>
          <h2 className="m-0 px-3 pt-2.5 text-xs font-semibold text-accent-red">{m.findings_waiting({ count: research.waiting.length })}</h2>
          {research.waiting.map((question) => (
            <Fold key={question.id} tone="red" title={question.text}>
              {question.why && <p dir="auto" className="m-0"><span className="text-text">{m.findings_why()}</span> {question.why}</p>}
              {question.meanwhile && <p dir="auto" className="m-0"><span className="text-text">{m.findings_meanwhile()}</span> {question.meanwhile}</p>}
              <Answer key={question.text} question={question} onAnswer={onAnswer} />
            </Fold>
          ))}
        </section>
      )}

      {research.assumptions.length > 0 && (
        <section className="flex shrink-0 flex-col gap-2">
          <h2 className={LABEL}>{m.findings_assumptions()}</h2>
          <div className={`${BOX} overflow-x-auto`}>
            <DataTable
              name="findings-assumptions"
              label={m.findings_assumptions()}
              className="text-sm"
              data={research.assumptions}
              rowKey={(assumption) => assumption.id}
              rowProps={ROW}
              columns={ASSUMPTION_COLUMNS()}
            />
          </div>
        </section>
      )}

      {(current.length > 0 || past.length > 0 || research.next.length > 0 || research.duties.length > 0 || research.decisions.length > 0 || research.notes.length > 0) && (
        <section className={BOX}>
          {current.length > 0 && (
            <Fold title={m.findings_current({ count: current.length })}>
              <ul className="m-0 flex list-none flex-col gap-3 p-0">{current.map((finding) => <Finding key={finding.id} finding={finding} />)}</ul>
            </Fold>
          )}
          {past.length > 0 && (
            <Fold title={m.findings_moved({ count: past.length })}>
              <ul className="m-0 flex list-none flex-col gap-3 p-0">{past.map((finding) => <Finding key={finding.id} finding={finding} reason={research.findings.find((next) => next.id === finding.replacedBy)?.replacesBecause} />)}</ul>
            </Fold>
          )}
          {research.next.length > 0 && (
            <Fold title={m.findings_next({ count: research.next.length })}>
              <ul className="m-0 flex flex-col gap-1 ps-4">{research.next.map((step, at) => <li key={at} dir="auto">{step}</li>)}</ul>
            </Fold>
          )}
          {research.duties.length > 0 && (
            <Fold title={m.findings_duties({ count: research.duties.length })}>
              <ul className="m-0 flex list-none flex-col gap-1.5 p-0">
                {research.duties.map((duty) => (
                  <li key={duty.id} dir="auto">
                    <span className="text-text">{duty.text}</span>
                    {duty.owner && ` · ${m.findings_owner({ owner: duty.owner })}`}
                    {duty.until && ` · ${m.findings_until({ until: duty.until })}`}
                  </li>
                ))}
              </ul>
            </Fold>
          )}
          {research.decisions.length > 0 && (
            <Fold title={m.findings_decisions({ count: research.decisions.length })}>
              <ul className="m-0 flex list-none flex-col gap-1.5 p-0">
                {research.decisions.map((decision) => (
                  <li key={decision.id} dir="auto">
                    <span className="text-text">{decision.text}</span>
                    {decision.why && <> <span>{m.findings_why()}</span> {decision.why}</>}
                  </li>
                ))}
              </ul>
            </Fold>
          )}
          {research.notes.length > 0 && (
            <Fold title={m.findings_notes({ count: research.notes.length })}>
              <ul className="m-0 flex list-none flex-col gap-1 p-0">
                {research.notes.map((note, at) => <li key={at} dir="auto"><span className="text-text">{note.place}</span> {note.message}</li>)}
              </ul>
            </Fold>
          )}
        </section>
      )}

      {(
        <section className="flex shrink-0 flex-col gap-2">
          <h2 className={LABEL}>{m.findings_sources()}</h2>
          {research.sources.length === 0 && research.searches.length === 0 && <p className="m-0 text-sm text-subtext">{m.findings_sources_none()}</p>}
          {research.searches.length > 0 && (
            <div className={BOX}>
              <Fold title={m.findings_searches({ count: research.searches.length })}>
                <ul className="m-0 flex list-none flex-col gap-1 p-0">
                  {research.searches.map((search, at) => <li key={at} dir="auto"><span className="text-text">{search.term}</span>{search.note && ` · ${search.note}`}</li>)}
                </ul>
              </Fold>
            </div>
          )}
          {research.sources.length > 0 && (
            <div className={`${BOX} overflow-x-auto`}>
              <Sources sources={research.sources} />
            </div>
          )}
        </section>
      )}

      <div className="shrink-0"><Button size="small" onClick={() => onOpenFile(path)}>{m.findings_open_file()}</Button></div>
    </div>
  );
}
