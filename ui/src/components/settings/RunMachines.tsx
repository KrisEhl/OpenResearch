import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import type { MachineChange, MachineView } from "@/api/api.gen";
import { autoDir, fmtNumber, ltr } from "@/utils/i18n";
import { m } from "@/paraglide/messages.js";
import { useMachines } from "@/hooks/useMachines";
import { defaultLocalName } from "@/utils/localMachine";
import { useWorkspace } from "@/hooks/useWorkspace";
import { useRunQueue } from "@/components/runs/QueuedRuns";
import { DataTable, Input, Switch } from "@/components/ui";
import type { DataColumn } from "@/components/ui";
import { cn } from "@/components/ui/cn";

export function useMachineLabel() {
  const { owner, machineName, oneMachine } = useMachines();
  const hardware = useQuery(owner.queries.getLocalMachineQuery()).data;
  const local = oneMachine ? defaultLocalName(hardware) : machineName("local");
  return (machine: Pick<MachineView, "id" | "name">) => autoDir(machine.id === "local" ? local : machineName(machine.name));
}

const ROW = () => ({ className: "border-t border-border" });

function CoresInput({ machine, save }: { machine: MachineView; save: (change: Omit<MachineChange, "id">) => void }) {
  const machineLabel = useMachineLabel();
  const [draft, setDraft] = useState<string | null>(null);
  const shown = draft ?? (machine.dedicatedCpus === null ? "" : String(machine.dedicatedCpus));
  function commit() {
    if (draft === null) return;
    const text = draft.trim();
    const cores = text === "" ? null : Number(text);
    setDraft(null);
    if (cores !== null && (!Number.isInteger(cores) || cores < 0)) return;
    if (cores !== machine.dedicatedCpus) save({ dedicatedCpus: cores });
  }
  return (
    <Input
      type="number"
      inputMode="numeric"
      min={0}
      max={machine.cpus ?? undefined}
      aria-label={m.run_machines_cores_for({ machine: machineLabel(machine) })}
      placeholder={machine.cpus === null ? "" : fmtNumber(machine.cpus)}
      value={shown}
      onChange={(event) => setDraft(event.target.value)}
      onBlur={commit}
      onKeyDown={(event) => {
        if (event.key === "Enter") event.currentTarget.blur();
      }}
      className="h-7 w-20 text-end tabular-nums"
    />
  );
}

const toMinute = (text: string) => {
  const [hours, minutes] = text.split(":").map(Number);
  return Number.isInteger(hours) && Number.isInteger(minutes) ? hours * 60 + minutes : null;
};

const toClock = (minute: number | null) =>
  minute === null ? "" : `${String(Math.floor(minute / 60)).padStart(2, "0")}:${String(minute % 60).padStart(2, "0")}`;

function HoursInput({ machine, save }: { machine: MachineView; save: (change: Omit<MachineChange, "id">) => void }) {
  const machineLabel = useMachineLabel();
  const [draft, setDraft] = useState<{ from: string; until: string } | null>(null);
  const shown = draft ?? { from: toClock(machine.onFrom), until: toClock(machine.onUntil) };
  function commit() {
    if (draft === null) return;
    const from = toMinute(draft.from);
    const until = toMinute(draft.until);
    if (draft.from === "" && draft.until === "") {
      setDraft(null);
      if (machine.onFrom !== null) save({ hours: null });
    } else if (from !== null && until !== null && from !== until) {
      setDraft(null);
      if (from !== machine.onFrom || until !== machine.onUntil) save({ hours: { from, until } });
    }
  }
  const name = machineLabel(machine);
  return (
    <span className="inline-flex items-center gap-1" onBlur={(event) => {
      if (!event.currentTarget.contains(event.relatedTarget)) commit();
    }}>
      <Input type="time" aria-label={m.run_machines_on_from({ machine: name })} value={shown.from} onChange={(event) => setDraft({ ...shown, from: event.target.value })} className="h-7 w-24 tabular-nums" />
      <span aria-hidden="true" className="text-muted">–</span>
      <Input type="time" aria-label={m.run_machines_on_until({ machine: name })} value={shown.until} onChange={(event) => setDraft({ ...shown, until: event.target.value })} className="h-7 w-24 tabular-nums" />
    </span>
  );
}

function GpuChoice({ machine, save }: { machine: MachineView; save: (change: Omit<MachineChange, "id">) => void }) {
  const machineLabel = useMachineLabel();
  if (!machine.gpus) return <span className="text-muted">{m.run_machines_no_gpus()}</span>;
  const all = Array.from({ length: machine.gpus }, (_, index) => index);
  const chosen = new Set(machine.dedicatedGpus ?? all);
  function toggle(index: number) {
    const next = all.filter((gpu) => (gpu === index ? !chosen.has(gpu) : chosen.has(gpu)));
    save({ dedicatedGpus: next.length === all.length ? null : next });
  }
  return (
    <span className="inline-flex flex-wrap gap-1">
      {all.map((index) => {
        const on = chosen.has(index);
        const state = machine.usedGpus.includes(index) || machine.busyGpus.includes(index);
        return (
          <button
            key={index}
            type="button"
            aria-pressed={on}
            aria-label={m.run_machines_gpu_for({ index: ltr(fmtNumber(index)), machine: machineLabel(machine) })}
            onClick={() => toggle(index)}
            className={cn(
              "h-6 min-w-6 cursor-pointer rounded-sm border px-1 font-mono text-xs tabular-nums transition-colors duration-120 ease-standard focus-visible:outline-2 focus-visible:outline-solid focus-visible:outline-focus",
              on ? "border-border-strong bg-surface text-text" : "border-border-variant text-muted line-through",
              on && state && "border-accent-teal",
            )}
          >
            {ltr(fmtNumber(index))}
          </button>
        );
      })}
    </span>
  );
}

export function RunMachinesSection() {
  const machineLabel = useMachineLabel();
  const workspace = useWorkspace();
  const queryClient = useQueryClient();
  const queue = useRunQueue();
  const [failure, setFailure] = useState<string | null>(null);

  async function save(id: string, change: Omit<MachineChange, "id">) {
    setFailure(null);
    try {
      const view = await workspace.api.changeMachine({ id, ...change });
      queryClient.setQueryData([...workspace.workspaceScope(), "runQueue"], view);
    } catch (error) {
      setFailure(error instanceof Error ? error.message : String(error));
    }
  }

  const columns: DataColumn<MachineView>[] = [
    {
      id: "machine",
      label: m.run_machines_col_machine(),
      sort: (machine) => machineLabel(machine),
      cell: (machine) => (
        <span className="flex flex-col">
          <span className="text-text">{machineLabel(machine)}</span>
          {machine.reach === "unreachable" && <span className="text-xs text-accent-red">{m.run_machines_unreachable()}</span>}
          {machine.reach === "needsAuth" && <span className="text-xs text-accent-amber">{m.remote_machine_needs_sign_in()}</span>}
        </span>
      ),
    },
    {
      id: "use",
      label: m.run_machines_col_in_use(),
      sort: (machine) => machine.usedCpus,
      cell: (machine) => {
        const total = machine.dedicatedCpus ?? machine.cpus;
        const cores = total === null
          ? m.run_machines_cores_used({ used: ltr(fmtNumber(machine.usedCpus)) })
          : m.swarm_compute_cores({ used: ltr(fmtNumber(machine.usedCpus)), total: ltr(fmtNumber(total)) });
        return (
          <span className="flex flex-col tabular-nums text-subtext">
            <span>{cores}</span>
            {machine.waiting > 0 && <span>{m.run_queue_waiting({ count: ltr(fmtNumber(machine.waiting)) })}</span>}
          </span>
        );
      },
    },
    {
      id: "cores",
      label: m.run_machines_col_cores(),
      cell: (machine) => <CoresInput machine={machine} save={(change) => void save(machine.id, change)} />,
    },
    {
      id: "gpus",
      label: m.run_machines_col_gpus(),
      cell: (machine) => <GpuChoice machine={machine} save={(change) => void save(machine.id, change)} />,
    },
    {
      id: "hours",
      label: m.run_machines_col_hours(),
      cell: (machine) => (
        <span className="flex flex-col gap-1">
          <HoursInput machine={machine} save={(change) => void save(machine.id, change)} />
          {machine.onFrom !== null && (
            <label className="inline-flex items-center gap-2 text-xs text-subtext">
              <Switch
                checked={machine.stopAtEnd}
                aria-label={m.run_machines_stop_at_end_for({ machine: machineLabel(machine) })}
                onClick={() => void save(machine.id, { stopAtEnd: !machine.stopAtEnd })}
              />
              <span aria-hidden="true">{m.run_machines_stop_at_end()}</span>
            </label>
          )}
        </span>
      ),
    },
    {
      id: "held",
      label: m.run_machines_col_start(),
      cell: (machine) => (
        <Switch
          checked={!machine.held}
          aria-label={m.run_machines_start_on({ machine: machineLabel(machine) })}
          onClick={() => void save(machine.id, { held: !machine.held })}
        />
      ),
    },
  ];

  return (
    <section className="mb-8" data-run-machines="">
      <h2 className="m-0 mb-1 text-lg">{m.run_machines_title()}</h2>
      <p className="m-0 mb-3 text-sm text-subtext">{m.run_machines_hint()}</p>
      {queue.isError ? (
        <p role="alert" className="m-0 text-sm text-accent-red">{m.run_queue_failed({ error: queue.error.message })}</p>
      ) : queue.data ? (
        <DataTable name="run-machines" label={m.run_machines_title()} className="text-sm" data={queue.data.machines} rowKey={(machine) => machine.id} rowProps={ROW} columns={columns} />
      ) : null}
      {failure && <p role="alert" className="m-0 mt-2 text-sm text-accent-red">{failure}</p>}
    </section>
  );
}
