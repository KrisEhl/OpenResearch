import { useQuery, useQueryClient } from "@tanstack/react-query";
import { ArrowUpToLine, X } from "lucide-react";
import { useState } from "react";
import type { QueueItem } from "@/api/api";
import type { QueueView } from "@/api/api.gen";
import { autoDir, fmtClock, fmtNumber, ltr } from "@/utils/i18n";
import { m } from "@/paraglide/messages.js";
import { useWorkspace } from "@/hooks/useWorkspace";
import { Button, IconButton, Tooltip } from "@/components/ui";
import { useMachineLabel } from "@/components/settings/RunMachines";


export function useRunQueue() {
  const workspace = useWorkspace();
  return useQuery({
    queryKey: [...workspace.workspaceScope(), "runQueue"],
    queryFn: ({ signal }) => workspace.api.getQueue(signal),
    staleTime: 3_000,
    refetchInterval: 10_000,
  });
}

export function waitingIn(view: QueueView | undefined, sessions: ReadonlySet<string>): QueueItem[] {
  return (view?.open ?? []).filter((entry) =>
    entry.state === "waiting" && entry.chatSessionId !== null && sessions.has(entry.chatSessionId));
}

export function QueuedRunRows({ entries, owners }: { entries: QueueItem[]; owners?: ReadonlyMap<string, string> }) {
  const workspace = useWorkspace();
  const queryClient = useQueryClient();
  const [failure, setFailure] = useState<string | null>(null);
  const [busy, setBusy] = useState<number | null>(null);

  async function change(entry: QueueItem, action: "cancel" | "first") {
    setBusy(entry.id);
    setFailure(null);
    try {
      const view = await workspace.api.changeQueue({ id: entry.label, action });
      queryClient.setQueryData([...workspace.workspaceScope(), "runQueue"], view);
    } catch (error) {
      setFailure(error instanceof Error ? error.message : String(error));
    } finally {
      setBusy(null);
    }
  }

  return (
    <>
      <ul role="list" className="m-0 flex list-none flex-col p-0 text-xs">
        {entries.map((entry, index) => {
          const owner = entry.chatSessionId ? owners?.get(entry.chatSessionId) : undefined;
          return (
            <li key={entry.id} data-queued-run={entry.label} className="group/queued flex min-w-0 items-center gap-2 py-0.5">
              <span className="shrink-0 font-mono tabular-nums text-subtext">{ltr(entry.label)}</span>
              <span className="flex min-w-0 flex-1 flex-col">
                <span className="truncate text-text">
                  {autoDir(entry.experiment)}
                  {owner && <span className="text-subtext"> · @{autoDir(owner)}</span>}
                </span>
                {entry.reason && <span className="text-muted">{autoDir(entry.reason)}</span>}
              </span>
              <span className="flex shrink-0 opacity-0 transition-opacity duration-120 ease-standard group-focus-within/queued:opacity-100 group-hover/queued:opacity-100">
                {index > 0 && (
                  <Tooltip interactive content={m.run_queue_first()}>
                    <IconButton size="small" aria-label={m.run_queue_first()} disabled={busy !== null} onClick={() => void change(entry, "first")}>
                      <ArrowUpToLine size={13} aria-hidden="true" />
                    </IconButton>
                  </Tooltip>
                )}
                <Tooltip interactive content={m.run_queue_remove()}>
                  <IconButton size="small" aria-label={m.run_queue_remove()} disabled={busy !== null} onClick={() => void change(entry, "cancel")}>
                    <X size={13} aria-hidden="true" />
                  </IconButton>
                </Tooltip>
              </span>
            </li>
          );
        })}
      </ul>
      {failure && <p role="alert" className="m-0 text-xs text-accent-red">{failure}</p>}
    </>
  );
}

type StuckRun = QueueView["stuck"][number];

function stuckCause(run: StuckRun, machine: string): string {
  if (run.cause === "lost") return m.run_stuck_lost({ machine });
  if (run.cause === "hours") return m.run_stuck_hours({ machine });
  if (run.cause === "held") return m.run_stuck_held({ machine });
  return m.run_stuck_unreachable({ machine, time: ltr(fmtClock(run.since)) });
}

function StuckRuns({ view, sessions }: { view: QueueView | undefined; sessions: ReadonlySet<string> }) {
  const machineLabel = useMachineLabel();
  const workspace = useWorkspace();
  const queryClient = useQueryClient();
  const mine = (chat: string | null) => chat !== null && sessions.has(chat);
  const stuck = (view?.stuck ?? []).filter((run) => mine(run.chatSessionId));
  const quiet = (view?.quiet ?? []).filter((run) => mine(run.chatSessionId));
  if (stuck.length === 0 && quiet.length === 0) return null;

  function restart(run: StuckRun, machine: string) {
    const target = view?.machines.find((candidate) => candidate.id === machine);
    const to = machineLabel(target ?? { id: machine, name: machine });
    workspace.dialogs.showConfirmDialog({
      title: m.run_stuck_confirm_title({ machine: to }),
      description: `${m.run_stuck_confirm_body({ machine: machineLabel({ id: run.machine, name: run.machineName }) })} ${run.saved ? m.run_stuck_saved() : m.run_stuck_zero()}`,
      confirmLabel: m.run_stuck_confirm(),
      destructive: true,
      onConfirm: async () => {
        const next = await workspace.api.changeQueue({ id: run.label, action: "restart", machine });
        queryClient.setQueryData([...workspace.workspaceScope(), "runQueue"], next);
      },
      onCancel: "close",
    });
  }

  return (
    <div data-run-stuck="" className="mb-2.5 flex flex-col gap-1 rounded-lg border border-border bg-surface px-3 py-2">
      {stuck.length > 0 && (
        <span className="inline-flex items-center gap-2 text-xs text-subtext">
          <span className="size-1.5 rounded-full bg-accent-red" aria-hidden="true" />
          {m.run_stuck_title({ count: ltr(fmtNumber(stuck.length)) })}
        </span>
      )}
      <ul role="list" className="m-0 flex list-none flex-col gap-1 p-0 text-xs">
        {stuck.map((run) => (
          <li key={run.id} data-stuck-run={run.label} className="flex min-w-0 flex-wrap items-center gap-2 py-0.5">
            <span className="shrink-0 font-mono tabular-nums text-subtext">{ltr(run.label)}</span>
            <span className="flex min-w-0 flex-1 flex-col">
              <span className="truncate text-text">{autoDir(run.experiment)}</span>
              <span className="text-muted">{stuckCause(run, machineLabel({ id: run.machine, name: run.machineName }))}</span>
              <span className="text-muted">{run.saved ? m.run_stuck_saved() : m.run_stuck_zero()}</span>
              {run.copyError && <span className="text-accent-red">{autoDir(run.copyError)}</span>}
            </span>
            <span className="flex shrink-0 flex-wrap gap-1">
              {run.room.length === 0 && <span className="text-muted">{m.run_stuck_no_room()}</span>}
              {run.room.map((machine) => {
                const target = view?.machines.find((candidate) => candidate.id === machine);
                return (
                  <Button key={machine} size="compact" onClick={() => restart(run, machine)}>
                    {m.run_stuck_restart_on({ machine: machineLabel(target ?? { id: machine, name: machine }) })}
                  </Button>
                );
              })}
            </span>
          </li>
        ))}
        {quiet.map((run) => (
          <li key={run.runId} data-quiet-run={run.runId} className="py-0.5 text-muted">
            {m.run_quiet({ run: ltr(run.runId), time: ltr(fmtClock(run.since)) })}
          </li>
        ))}
      </ul>
    </div>
  );
}

export function QueuedRuns({ sessions, owners }: { sessions: ReadonlySet<string>; owners?: ReadonlyMap<string, string> }) {
  const queue = useRunQueue();
  const entries = waitingIn(queue.data, sessions);
  if (queue.isError) {
    return <p role="status" className="m-0 mb-2.5 text-xs text-accent-red">{m.run_queue_failed({ error: queue.error.message })}</p>;
  }
  const stuck = <StuckRuns view={queue.data} sessions={sessions} />;
  if (entries.length === 0) return stuck;
  return (
    <>
    {stuck}
    <div data-run-queue="" className="mb-2.5 flex flex-col gap-1 rounded-lg border border-border bg-surface px-3 py-2">
      <span className="inline-flex items-center gap-2 text-xs text-subtext">
        <span className="size-1.5 rounded-full bg-accent-amber" aria-hidden="true" />
        {m.run_queue_waiting({ count: ltr(fmtNumber(entries.length)) })}
      </span>
      <QueuedRunRows entries={entries} owners={owners} />
    </div>
    </>
  );
}
