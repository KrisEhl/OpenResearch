import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { timeAgo } from "@/api/api";
import type { StandbyChange, StandbyView } from "@/api/api.gen";
import { autoDir, ltr } from "@/utils/i18n";
import { m } from "@/paraglide/messages.js";
import { useWorkspace } from "@/hooks/useWorkspace";
import { useRunQueue } from "@/components/runs/QueuedRuns";
import { Button, DataTable, Input } from "@/components/ui";
import type { DataColumn } from "@/components/ui";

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
  const homeKey = [...workspace.workspaceScope(), "home"];
  const home = useQuery({
    queryKey: homeKey,
    queryFn: ({ signal }) => workspace.api.getHome(signal),
    refetchInterval: 30_000,
  });
  const [moving, setMoving] = useState(false);
  const [moved, setMoved] = useState<string | null>(null);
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

  function handOff(target: string, machine: string) {
    workspace.dialogs.showConfirmDialog({
      title: m.home_hand_off_title({ machine }),
      description: m.home_hand_off_body({ machine }),
      confirmLabel: m.home_hand_off(),
      destructive: true,
      onCancel: "close",
      onConfirm: async () => {
        setFailure(null);
        setMoving(true);
        try {
          const view = await workspace.api.changeHome({ action: "handOff", target });
          queryClient.setQueryData(homeKey, view);
          setMoved(view.next ?? null);
        } catch (error) {
          setFailure(error instanceof Error ? error.message : String(error));
        } finally {
          setMoving(false);
        }
      },
    });
  }

  function claim(machine: string) {
    workspace.dialogs.showConfirmDialog({
      title: m.home_claim_title(),
      description: m.home_claim_body({ machine }),
      confirmLabel: m.home_claim(),
      destructive: true,
      onCancel: "close",
      onConfirm: async () => {
        setFailure(null);
        try {
          queryClient.setQueryData(homeKey, await workspace.api.changeHome({ action: "claim" }));
          setMoved(null);
        } catch (error) {
          setFailure(error instanceof Error ? error.message : String(error));
        }
      },
    });
  }

  const replacedBy = home.data?.replacedBy ?? null;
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
      id: "handOff",
      label: m.home_hand_off(),
      cell: (standby) => {
        if (!standby.target.startsWith("ssh:")) return null;
        const machine = autoDir(standby.target.slice(4));
        return (
          <Button size="small" disabled={moving || replacedBy !== null} aria-label={m.home_hand_off_to({ machine })} onClick={() => handOff(standby.target, machine)}>
            {moving ? m.home_handing_off() : m.home_hand_off()}
          </Button>
        );
      },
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
      {replacedBy !== null && (
        <div role="status" data-home-replaced="" className="mb-3 flex flex-wrap items-center gap-2 rounded-lg border border-border bg-surface px-3 py-2 text-sm">
          <span className="text-text">{m.home_replaced({ machine: autoDir(replacedBy) })}</span>
          <Button size="small" onClick={() => claim(autoDir(replacedBy))}>{m.home_claim()}</Button>
        </div>
      )}
      {moved && <p role="status" className="m-0 mb-3 text-sm text-text">{ltr(moved)}</p>}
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
