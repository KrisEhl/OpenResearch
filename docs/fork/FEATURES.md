# Fork features

Each section says what the feature does, how to use it, where the code is, what it does not do,
and how it is tested. Commits are in [FORK_CHANGES.md](../../FORK_CHANGES.md).

## 1. Research record and the Findings tab

### What it does

Agents keep one file, `research.md`, at the top of a project's artifacts, in a fixed format:
goal, what we are doing, where we stand, results, questions for the user, assumptions, findings
(with what each rests on and what it replaced), duties, decisions, runs not used, next steps,
sources and search terms. The Findings tab (Cmd+Shift+D) shows it, flags what is missing or out of
date, and lets the user answer a waiting question; the answer goes to the open chat.

### Checks

- `orx research check` lists every problem with its place and how to fix it, and exits 1 if there
  are any.
- The checks also read the store: a finding that rests on a run orx does not know, and a `Q<n>`
  under Next that is not in the queue, are problems. A finished experiment no finding rests on is
  a note.
- With `requireResearchRecord: true`, a chat cannot launch a run while the record is missing or
  has problems. The refusal lists them.

### Code

`crates/projects/src/research.rs` (parser and checks), `crates/runs/src/commands/record.rs`,
`crates/runs/src/commands/record.rs` (checks against the store),
`crates/orx/src/commands/research.rs`, `ui/src/components/files/FindingsTab.tsx`,
`shipped-prompts/skills/orx-research-record/SKILL.md`.

### Limits

- The format is fixed; a project whose work does not fit it (a pure literature survey, for
  example) still has to fill it.
- Nothing checks that the text is true or coherent, only that the parts are there and refer to
  things that exist.
- No figure in the tab, no links from "Rests on" to the run, no "read in full" mark on sources.

### Tests

`e2e/tests/findings.spec.ts`, `e2e/tests/research.spec.ts`, `e2e/tests/fresh.spec.ts`.

## 2. Launch rules

| Rule | Setting | Refuses |
| --- | --- | --- |
| Clean record | `requireResearchRecord` | A run while `research.md` is missing or has problems |
| Learned line | `requireLearnedSince` | A run while an earlier experiment of the chat finished without a `Learned:` line in its description |
| Main metric | a project's `mainMetric` | An experiment whose run view does not lead with the project's main metric |

Code: `crates/runs/src/commands/engine.rs`, `crates/runs/src/learned.rs`,
`crates/runs/src/main_metric.rs`. Tests: `findings.spec.ts`, `learned-gate.spec.ts`,
`progress-chart.spec.ts`.

## 3. Run queue

### What it does

With `queueRuns: true`, `orx exp run` on `local` or `ssh` queues a run that cannot start now and
orx starts it later, in order. Without the setting, such a run is refused as before. Cores, GPUs
and hours apply either way.

### How a run is judged

A waiting run starts when all of this holds:

1. Its experiment still exists and is not archived.
2. The runs named with `--after` have ended (`--after-ok`: ended with "done").
3. Its swarm is running and below its cap of runs in flight.
4. Its machine is not held, is inside its hours, and can be reached.
5. The machine has the cores (`--cpus`, default 1) and GPUs (`--gpus`, default 0) free. A GPU
   whose memory is mostly used by other work is not handed out.
6. No run that has waited 15 minutes for the same machine is ahead of it.
7. The experiment's branch has no new commits since the run was queued. If it has, the run is
   held and its chat is told; releasing it runs the new code.

A run that can never fit (it asks for more than the machine gives orx) is held, not left waiting.

### Entry states

`waiting`, `held`, `starting`, `started`, `cancelled`. Every change is written to
`scheduler_events`.

### Using it

- Agents: `orx exp run … --cpus 4 --gpus 1`; `orx queue` shows machines, the waiting runs in the
  order they will start, and why each waits.
- User: the waiting list is in the chat's runs strip and in the swarm's compute panel, with
  "Start first" and "Remove from queue".
- Machines: Settings, Compute, "Room for runs": cores and GPUs orx may use, hours, and a start
  switch per machine.

### What a run gets

`ORX_CPUS`, `CUDA_VISIBLE_DEVICES` (only its GPUs, when it asked for any), `ORX_ATTEMPT`,
`ORX_CHECKPOINT_DIR`.

### Code

`crates/runs/src/commands/queue.rs` (`ask`, `decide`, `fits`, `pass`, `dispatch`,
`run_queue`), `crates/runs/src/db/queue.rs`, `crates/store/migrations/9001_fork_run_queue/`,
`crates/orx/src/commands/queue.rs`, `ui/src/components/runs/QueuedRuns.tsx`,
`ui/src/components/settings/RunMachines.tsx`.

### Limits

- Memory is not counted. Cores are bookkeeping: nothing stops a run from using more.
- An ssh machine's size is known only after orx has read it over a live connection. Until then
  it has no limit.
- Hours are in the home's time zone.
- Only `local` and `ssh` runs queue. Slurm, Kubernetes, Modal and the others go straight to their
  own scheduler.
- Waiting reasons are English only.

### Tests

`e2e/tests/queue.spec.ts` (six tests).

## 4. Runs on any machine with room

`orx exp run --any-machine` says the run needs nothing that only one machine has. When the machine
it names cannot take it, orx starts it on another that fits: this computer or an ssh machine whose
cores (and GPUs, if needed) orx has read. The reply to the run command, or a `[QUEUE]` message for
a run that waited, names the machine. A held machine gets no such runs.

Limits: orx does not know whether the run's data and tools exist on the other machine; the agent
vouches for that by adding the flag. A machine never used for a run is not a candidate. Tested
only from a held fake ssh machine onto this computer.

Code: `fits` and `placed_text` in `crates/runs/src/commands/queue.rs`.

## 5. Machine hours

A machine can be on between two times of day. Outside them no run starts there. Inside them, an
unreachable machine is a complaint: the waiting reason says so and the run's chat is told once.

"Stop runs at the end" (per machine, off by default): once the hours are over, orx copies a
resumable run's checkpoints one more time and stops every run on that machine. The run is listed
as stopped with the stuck runs, its chat is told, and only the user restarts it. A restart on the
same machine waits for its hours.

Code: `stop_at_hours_end` in `crates/runs/src/commands/durable.rs`, migration `9002`.

## 6. Checkpoints, stuck runs and restart

### What it does

- Every queued run gets `ORX_CHECKPOINT_DIR`, a folder that outlives the run, and `ORX_ATTEMPT`.
- `--resumable` says the run continues from that folder. For an ssh machine the folder is copied
  home every 10 minutes.
- A run is listed as **stuck** when its machine has not answered for 10 minutes, lost it, is
  held, or stopped it at the end of its hours. Its chat is told once.
- A run with no log output for 15 minutes is listed as **quiet**.

### Restart

orx never restarts a run and agents cannot. The user does, with "Restart on <machine>" next to
the stuck run or `orx queue restart <Q>`. The restarted run is attempt 2, goes to the front of the
queue, and finds its checkpoints if they reached the home.

### Code

`crates/runs/src/commands/durable.rs`, `crates/runs/src/env.rs`,
`crates/compute/src/adapters/ssh.rs`,
`shipped-prompts/skills/orx-experiment-runs/references/resumable.md`.

### Limits

Checkpoint copies from a real ssh machine, the sleep detection and the quiet notice have not been
exercised outside the tests' local machine.

## 7. Start a chat fresh from the record

`/fresh` in a chat, or the button in a swarm member's chat header: the agent gets one turn to
bring `research.md` up to date and write a handoff note
(`<artifacts>/handoff/<member>.md`), then the chat continues in a new agent session told to read
the record, the note, the queue and its runs. `/fresh-now` skips the first turn. The chat keeps
its id, its runs and its place in a swarm.

Code: `crates/chats/src/fresh.rs`, `crates/chats/src/switch.rs`, `crates/chats/src/handoff.rs`,
`ui/src/components/chat/ChatPanel.tsx`. Tests: `e2e/tests/fresh.spec.ts`.

Limits: the user starts it; orx does not know how full a chat's context is.

## 8. Standby copies

`orx standby add ssh:<machine>` or a folder, also in Settings, Compute. Every 10 minutes orx
copies a snapshot of the store, `settings.json`, the data folder, and project folders outside it
(without what their `.gitignore` leaves out). A copy older than 30 minutes is shown as old.

Never copied: agent sign-ins, keys, lock files, the worker programs. Only the user sets a standby;
an agent is refused. Needs `rsync` on both sides.

Layout on the target: `~/.orx/standby/<home's name>/` on an ssh machine, or
`<folder>/openresearch-standby/`, holding `home/` (store, settings, manifest), `data/` and
`outside/<project id>/`.

Code: `crates/runs/src/commands/standby.rs`, `crates/orx/src/commands/standby.rs`,
`ui/src/components/settings/Standbys.tsx`. Tests: `e2e/tests/standby.spec.ts`.

## 9. Moving the home

### What it does

- `orx home hand-off ssh:<machine>` (or "Hand off" next to an ssh standby): a last copy, then
  that machine takes over and this computer stops starting runs. Runs on other machines keep
  going.
- `orx home take-over` on a machine that holds a standby copy does the same after the old home
  is lost.
- `orx home claim` makes a computer the home again.

### How two homes are kept apart

Each home has a counter, in its store and in `~/.orx/home.json` on the machines it uses. A home
that sees a higher counter stops starting runs, restarting, dispatching and copying until the
user claims.

### After a move

Paths in the store are rewritten, projects from outside the data folder land in
`<data>/moved/<id>`, and every chat's agent starts a new session from what is stored.

### Needs

This fork's orx of the same version on the target
(`node scripts/install-fork-remote.mjs <machine>`), and each agent signed in there once.

### Code

`crates/runs/src/commands/home.rs`, `crates/orx/src/commands/home.rs`,
`crates/chats/src/switch.rs` (`rehome`), `crates/ssh/src/lib.rs` (`run_direct`, `push_dir`).

### Limits

- A hand-off does not wait for running agent turns; a turn still running on the old home is cut
  off from the new one.
- Runs still going on the old home's own computer block a hand-off.
- A run the copy does not know is not adopted after a loss.
- The worker program is unchanged: it does not refuse an old home. Only a home running this build
  steps down.
- Tested with a throwaway home and no chats; never from the live home.

## 10. Cost tab and the command log

- **Cost tab** (Cmd+Shift+K): turns, failures, retries, time and tokens (in, cached, not cached,
  out) by who started the turn, by chat and by model; the turns spent on the record, on research
  reviews and on refused launches; tool calls and `orx` commands with timing; the latest failures.
- **Command log:** each `orx` command run from a chat is appended to
  `<data dir>/cost-log/YYYY-MM.jsonl` with name, duration, outcome and error text. Arguments are
  left out because they can hold secrets. Retries of a turn are logged with their reason.
- Nothing leaves the machine and agents supply nothing.

Code: `crates/orx/src/commands/up/cost.rs`, `crates/turns/src/db/cost.rs`,
`crates/system/src/cost_log.rs`, `ui/src/components/runs/CostTab.tsx`.

## 11. Progress tab

- One table of every experiment, newest first, with a Status column.
- A project picks its main metric from the menu on the chart's title.
- Dragging on the chart zooms either axis; Cmd+Z undoes; the zoom and the Experiment or Time
  choice are remembered.
- A handle resizes the list against the chart.

Code: `ui/src/components/runs/ExperimentsClimb.tsx`, `ui/src/components/runs/MainMetricMenu.tsx`.

## 12. Tables, tabs and keys

- **Every table in a tab** is built on `DataTable`: click to sort, drag a column edge to resize,
  remembered per table.
- **Side panel:** tabs can be reordered, the panel hides and comes back, Settings closes with a
  button or Escape.
- **Cmd+Option+Down / Up** step through the working chats and then the inbox.
- **Model picker** shows the usage left per model.

## 13. Smaller fixes

- Companion chats rejoin the sidebar once their swarm ends.
- A queued agent switch no longer waits on the usage limit it is escaping.
- SSH runs keep their machine awake (`orx-host --keep-awake`).

## What the fork stores

| Where | What |
| --- | --- |
| Store tables (migration `9001`) | `run_queue`, `machines`, `scheduler_events`, `standbys`, `home_state` |
| Store columns (migration `9002`) | `machines.stop_at_end`, `run_queue.stopped_for` |
| `<data dir>/cost-log/` | The command and retry log |
| `<data dir>/checkpoints/` | One folder per queued run |
| `~/.orx/home.json` on each machine | The home's counter and name |
| `~/.orx/standby/` on a standby machine | The copies |
| Project artifacts | `research.md`, `handoff/<member>.md` |
| Browser storage | Table sorts and widths, chart zoom, the Cost tab's open state |
