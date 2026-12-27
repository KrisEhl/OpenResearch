import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { timeAgo } from "../../api";
import type { StandbyChange, StandbyView } from "../../api.gen";
import { autoDir, ltr } from "../../i18n";
import { m } from "../../paraglide/messages.js";
import { useWorkspace } from "../../workspace";
import { useRunQueue } from "../run/QueuedRuns";
import { Button, DataTable, Input } from "../ui";
import type { DataColumn } from "../ui";

const ROW = () => ({ className: "border-t border-border" });

export function StandbysSection() {
  const workspace = useWorkspace();
  const queryClient = useQueryClient();
  const queue = useRunQueue();
  const key = [...workspace.workspaceScope(), "standbys"];
  const standbys = useQuery({
    queryKey: key,
    queryFn: ({ signal }) => workspace.api.getStandbys(signal),
    refetchInterval: (query) => (query.state.data?.standbys.some((standby) => standby.copying || standby.copiedAt == null) ? 2_000 : 30_000),
  });
  const [folder, setFolder] = useState("");
  const [failure, setFailure] = useState<string | null>(null);

  async function change(body: StandbyChange): Promise<boolean> {
    setFailure(null);
    try {
      queryClient.setQueryData(key, await workspace.api.changeStandbys(body));
      return true;
    } catch (error) {
      setFailure(error instanceof Error ? error.message : String(error));
      return false;
    }
  }

  const rows = standbys.data?.standbys ?? [];
  const taken = new Set(rows.map((standby) => standby.target));
  const machines = (queue.data?.machines ?? []).filter((machine) => machine.id.startsWith("ssh:") && !taken.has(machine.id));

  const columns: DataColumn<StandbyView>[] = [
    {
      id: "place",
      label: m.standby_col_place(),
      sort: (standby) => standby.place,
      cell: (standby) => <span className="wrap-anywhere text-text">{ltr(standby.place)}</span>,
    },
    {
      id: "copied",
      label: m.standby_col_copied(),
      sort: (standby) => standby.copiedAt ?? 0,
      cell: (standby) => (
        <span className="flex flex-col text-subtext">
          <span>{standby.copiedAt == null ? m.standby_never() : ltr(timeAgo(standby.copiedAt))}</span>
          {standby.copying && <span>{m.standby_copying()}</span>}
          {standby.old && !standby.copying && <span className="text-accent-amber">{m.standby_old()}</span>}
          {standby.copyError && <span role="alert" className="wrap-anywhere text-accent-red">{m.standby_failed({ error: ltr(standby.copyError) })}</span>}
        </span>
      ),
    },
    {
      id: "remove",
      label: m.standby_remove(),
      cell: (standby) => (
        <Button size="small" aria-label={m.standby_remove_place({ place: ltr(standby.place) })} onClick={() => void change({ action: "remove", id: standby.id })}>
          {m.standby_remove()}
        </Button>
      ),
    },
  ];

  return (
    <section className="mb-8" data-standbys="">
      <h2 className="m-0 mb-1 text-lg">{m.standby_title()}</h2>
      <p className="m-0 mb-3 text-sm text-subtext">{m.standby_hint()}</p>
      {standbys.isError ? (
        <p role="alert" className="m-0 text-sm text-accent-red">{standbys.error.message}</p>
      ) : rows.length > 0 ? (
        <DataTable name="standbys" label={m.standby_title()} className="text-sm" data={rows} rowKey={(standby) => String(standby.id)} rowProps={ROW} columns={columns} />
      ) : standbys.data ? (
        <p className="m-0 text-sm text-subtext">{m.standby_none()}</p>
      ) : null}
      <form
        className="mt-3 flex flex-wrap items-center gap-2"
        onSubmit={(event) => {
          event.preventDefault();
          const target = folder.trim();
          if (target === "") return;
          void change({ action: "add", target }).then((added) => {
            if (added) setFolder("");
          });
        }}
      >
        <Input
          aria-label={m.standby_folder_label()}
          placeholder="/Volumes/Backup"
          dir="ltr"
          value={folder}
          onChange={(event) => setFolder(event.target.value)}
          className="h-7 w-72"
        />
        <Button size="small" type="submit" disabled={folder.trim() === ""}>{m.standby_add_folder()}</Button>
        {machines.map((machine) => (
          <Button key={machine.id} size="small" onClick={() => void change({ action: "add", target: machine.id })}>
            {m.standby_add_machine({ machine: autoDir(machine.name) })}
          </Button>
        ))}
        {rows.length > 0 && <Button size="small" onClick={() => void change({ action: "copy" })}>{m.standby_copy_now()}</Button>}
      </form>
      {failure && <p role="alert" className="m-0 mt-2 text-sm text-accent-red">{failure}</p>}
    </section>
  );
}
