# Compute use and resilience: design

Status: built and installed by 2026-12-28, except what "Built so far" and [docs/fork/FOLLOW_UP.md](docs/fork/FOLLOW_UP.md) list as open. Written 2026-12-25 for this fork.

This document plans how orx should schedule experiment runs, survive a machine dropping out,
survive an agent losing its context, and let the home machine move. It builds on two research
passes (sources in [Evidence](#evidence)) and on a reading of the current code.

## Built so far

Built by 2026-12-26:

- **Stage 1, queue and dispatcher.** `orx exp run` queues a run that cannot start and code starts
  it later; `--after`, `--after-ok`, `--priority`; `orx queue` with list, cancel, hold, release,
  first, priority; a failed start puts the entry on hold and tells its chat; headroom wake-ups are
  skipped while a swarm has runs waiting; tables `run_queue`, `machines`, `scheduler_events` in
  migration `9001`; a copy of the store is kept as `store.db.before-fork` before that migration first
  runs.
- **Stage 2, in part.** Machines are sized in cores and GPUs, not slots. A run states what it needs
  with `--cpus` (default 1) and `--gpus` (default 0). Each machine has what it has, read from its
  load sample, and what the user gives orx, set through `POST /api/machines`, plus a hold switch. A
  run starts only where its cores and GPUs are free, gets its GPUs through `CUDA_VISIBLE_DEVICES`
  and its cores as `ORX_CPUS`, and is refused on arrival when it can never fit. A GPU whose memory
  is in use by other work is not handed out. No screen for any of this yet.

Also built:

- **Hours per machine.** A machine can be on between two times of day. Outside them no run starts
  there and nobody is told. Inside them, an unreachable machine is a complaint: the waiting reason
  says so and the run's chat is told once, with how to move the run.
- **Unreachable and signed-out machines** are waiting reasons.
- **Room is kept for a run that has waited 15 minutes for cores or GPUs:** later runs on that
  machine wait behind it.
- **The code a queued run starts with is checked.** If the experiment's branch has new commits
  since the run was queued, the run is put on hold and its chat is told; releasing it runs the new
  code.
- **In the app:** waiting runs with their reasons in the chat's runs strip and in the swarm's
  compute panel, with "Start first" and "Remove from queue"; "Room for runs" in Settings, Compute,
  with cores, GPUs, hours and a start switch per machine. Both refresh on the existing runs event.
- **Agents are told** to state `--cpus` and `--gpus`.

Where the build differs from the text below:

- Queueing is behind the setting `queueRuns`, off by default, as the fork's rules ask for a change
  in what agents see. Off, a run that cannot start is refused as before. Cores, GPUs and hours
  apply either way.
- There are no slots. Capacity follows what each run says it needs.
- A run that states nothing counts as one core and no GPU, and sees every GPU as before.
- An ssh machine's size is only known while orx has a live connection to it. Until then it has no
  limit.
- Memory is not counted, and cores are bookkeeping: nothing stops a run from using more.
- A machine's hours are in the home machine's time zone.
- A run still going when its machine's hours end goes on, unless the machine's "Stop runs at
  the end" switch is on: then orx stops it, keeps its checkpoints, and the user restarts it.
- There is no `purpose` field; the experiment's title is shown.
- Waiting reasons are English only, like error text.
- Not built: a command to remove the fork tables again.

Added on 2026-12-26:

- **Stage 4, checkpoints.** Every queued run gets `ORX_ATTEMPT` and a folder in
  `ORX_CHECKPOINT_DIR` that outlives the run. `orx exp run --resumable` says the run continues from
  it. For a resumable run on an ssh machine the folder is copied home every 10 minutes and at the
  end, up to 4 GB.
- **Stage 5, noticing.** A run whose machine has been unreachable for 10 minutes, or that orx marked
  lost, is listed as stuck and its chat is told once. A running run with no log output for 15
  minutes is listed as quiet. A Linux worker that went to sleep is noticed by its suspend counter.
- **Stage 10, restart.** Only the user restarts a run: "Restart on <machine>" next to the stuck run,
  or `orx queue restart Q12 --on <machine>`. An agent that tries is refused. The restart is attempt
  2 of the same queue entry, goes to the front, and gets the checkpoints.
- **Stage 6, the record.** `## Duties`, `## Decisions` and `## Runs not used` in `research.md`,
  shown in the Findings tab. The record is checked against the store: a finding that rests on an
  unknown run, or a `Q<n>` under Next that is not in the queue, is a problem; a finished experiment
  no finding rests on is a note.
- **Stage 7, start fresh.** `/fresh` in a chat: the agent gets one turn to update the record and
  write a handoff note, then the chat continues in a new agent session that is told to read the
  record, the note, the queue and its runs. `/fresh-now` skips the first turn. The chat keeps its
  id, its runs and its place in a swarm.
- **Stage 8, standby copy.** Settings, Compute, "Standby copies", or `orx standby`: every 10 minutes
  orx copies a snapshot of the store, `settings.json`, the data folder and project folders outside
  it to an ssh machine or a folder. Agent sign-ins and keys are left out. Only the user sets it.

Where this differs from the text below:

- No heartbeat file from the wrapper; the host program is unchanged. Quiet is 15 minutes without
  log output, the same for every run.
- Sleep is noticed on Linux workers only.
- Copies need `rsync` on both sides.
- Only the checkpoint folder is copied home, not a run's whole output directory.
- A run in a container does not get the checkpoint folder on ssh machines.
- Project folders outside the data folder are copied without what their `.gitignore` leaves out.
- **Stages 11 and 12, moving the home.** `orx home hand-off ssh:<machine>` or "Hand off" in
  Settings: last copy, the machine takes over, this computer stops starting runs. `orx home
  take-over` rebuilds a home from a standby copy after a loss. Tested by handing a test home from
  the Mac to a Linux machine.
- The home counter is kept by the homes, in the store and in `~/.orx/home.json` on each machine. The
  host program is unchanged, so a worker does not refuse an old home by itself: an old home running
  this build stops when it sees the higher counter, within a minute of reaching the machine.
- A hand-off does not wait for agent turns. A turn still running on the old home is cut off from the
  new one. Runs on the old home's own computer block the hand-off.
- A run the copy does not know is not adopted after a loss.
- The target needs this fork's orx, installed with `node scripts/install-fork-remote.mjs`.
- Built on 2026-12-27 at the user's request: `--any-machine` places a run on another machine
  with room (the agent opts in per run, because machines differ in what is installed), and a
  machine can stop its runs when its hours end (per machine, off by default).
- Not built: start fresh by rule (the server does not track how full a chat's context is) and the
  takeover test.

## Goals

| # | Goal | Today |
|---|---|---|
| G1 | Compute is used well without relying on the director's judgement | One limit per swarm; agents fill slots by hand |
| G2 | Losing a worker machine, or taking it offline, loses little work | Runs on it are marked unreachable and wait forever |
| G3 | Losing or restarting any agent's context, the director's included, loses no plan | Plans and duties live in each chat's context |
| G4 | The home machine can move, and a full copy of everything exists elsewhere | Everything sits on one Mac |

Out of scope: several homes writing at the same time, fair-share accounting between agents,
pre-empting a running run for a more important one, and anything that sends data off the user's
machines.

## Terms

- **Home**: the machine that runs `orx up`, holds the store, runs the coordinator and the agents.
- **Worker**: a machine that executes runs. The home can also be a worker.
- **Run**: one execution of an experiment, as today.
- **Queue entry**: a run someone asked for that has not started yet.
- **Slot**: one unit of a machine's capacity for runs.
- **Record**: the project's `research.md`.

## How it works today

Read from the code on `feat/findings-tab` after the v0.3.0 merge.

### Starting runs

- Every agent, including every swarm member, starts runs with `orx exp run <exp> --backend … --host …`.
  The agent picks the machine.
- A swarm has one limit, `max_concurrent_runs` (`crates/chats/src/swarm.rs:272`). `admit_swarm_run`
  (`swarm.rs:1422`) refuses a launch past it and tells the agent to post on the board and try again.
- Nothing holds a refused run. Chats outside a swarm have no limit.
- When a slot is free, the coordinator sweep wakes idle members with a "compute headroom" message
  (`swarm.rs:3414`), least recently woken first. Each wake is a full agent turn. In the Santa project
  these were 884 turns and 766M input tokens in seven days.
- "Keep every slot filled" is text in `shipped-prompts/skills/orx-swarm-director/SKILL.md`, not code.

### Machines

- Each worker runs the `orx-host` program, installed and updated by the home. It already has:
  - a wrapper process around every run (`crates/supervisor/src/wrap/mod.rs`) with a run directory
    holding `launch.json`, `run.sh`, `started`, `exit.json`;
  - a keep-awake hold while a run is active (`crates/supervisor/src/wrap/awake.rs`);
  - a load sample: CPU, memory, disk, per-GPU use and memory (`orx_usage::MachineUsage`,
    request `Sample`);
  - the machine's boot id, so a reboot is detected.
- Run phases are `submitting, starting, running, done, failed, cancelled, lost`
  (`crates/compute/src/run.rs:141`). Contact is tracked separately: `live, unreachable, needs auth,
  unreconciled, stopping`.
- An unreachable run keeps its phase. orx retries and tells the owning chat
  (`crates/runs/src/reconcile.rs:232`). It never restarts the run elsewhere.
- Run output and logs stay on the worker and are read back on demand.
- There is no per-machine limit, no "take this machine offline", and no check that a run is making
  progress.

### Agents

- An agent is a long chat. A swarm member's plan, its reasons and its standing duties are in that
  chat's context. Compaction summarises them and carries them forward, stale ones included.
- Board posts, runs and experiments are in the store and survive any chat.
- The record holds goal, state, results, findings, next steps and sources. `orx research check`
  checks its form. Nothing compares it with the actual runs.
- orx can already rebuild a chat's context in a new agent session: `handoff::recovery_snapshot`
  (`crates/chats/src/handoff.rs:498`) and `switch_member_agent` (`swarm.rs:1992`) do this when a
  member changes model.

### The home

- The data directory `~/.local/share/openresearch/` holds `store.db` (209 MB), `files/` (1.3 GB),
  `repos/`, `worktrees/`, `run-logs/`, `source-snapshots/`, `chat-attachments/`, `cost-log/`.
  Settings are in `~/.config/openresearch/settings.json`.
- **Connect to remote** already exists (`crates/remote-app/src/gateway.rs`): orx installs itself on
  another machine with its own store there, and the app on the Mac becomes a window onto it. Work on
  that machine keeps running when the Mac disconnects.
- `orx project share` writes a project with its chats, logs and artifacts to a `.orx` file, and
  `orx project import` opens it as a new project.
- Each agent's own session files (for example Claude Code's) and its sign-in live outside the orx
  data directory, on the home.

So a second home is possible today, but only for new work. Nothing moves an existing project with
its unfinished runs, and nothing keeps a copy current.

## Constraints

- **Fork tables in the store are one-way.** `require_known_migrations` in
  `crates/store/src/open.rs` refuses a store with a migration the running build does not know. Once
  the fork adds a migration, the official app and every older fork build refuse this store. Decided
  2026-12-25: accepted, the fork comes first. See [Where the queue is stored](#where-the-queue-is-stored).
- **Unfinished runs must survive a new build** (AGENTS.md). Every stage below must pick up runs
  started by the build before it.
- **Nothing new leaves the user's machines.**
- **The host program's protocol is shared with upstream.** Additions must be optional fields, so a
  worker updated by either build still answers.

## Design overview

Five parts, each useful without the later ones:

1. **Queue and dispatcher.** Asking for a run puts it in a queue; code starts it.
2. **Machine registry.** Each machine has slots, a state and a health reading.
3. **Run durability.** Runs save progress, results are copied home, a silent machine is noticed,
   and a lost run can restart elsewhere.
4. **Externalised agent state.** Plans, duties and decisions live in the queue and the record, so
   any chat can be restarted from them.
5. **Home mobility.** A standby copy, a planned move, and recovery after the home is lost.

```
 agents / user ──ask for a run──▶  QUEUE  ──dispatcher (code)──▶  MACHINES (slots, state, health)
        ▲                            │                                  │
        │                            ▼                                  ▼
   record + board  ◀── checked against ── runs, attempts, checkpoints copied home
        │
        └── a fresh agent starts from: record + queue + board + its role

 HOME (store, queue, files) ──continuous copy──▶ STANDBY   ·   planned move   ·   recovery
```

## Part 1: queue and dispatcher

### What a queue entry holds

| Field | Meaning |
|---|---|
| `id` | `Q12`, unique per home |
| `project`, `experiment` | What to run |
| `commit` | The exact commit, pinned when the entry is made |
| `askedBy` | Chat, and swarm member if any |
| `purpose` | One sentence: what this run tests and what the answer changes |
| `needs` | Slots (default 1), GPUs (default 0), and optionally cores and memory |
| `place` | "any machine of backend X", or one machine pinned |
| `priority` | `low`, `normal`, `high`; the user's manual order wins over it |
| `after` | Runs that must end first, each with "ended" or "ended well" |
| `resumable` | Whether the run follows the checkpoint convention |
| `launch` | The remaining launch options, as given to `orx exp run` |
| `state` | `waiting`, `held`, `starting`, `started`, `cancelled`, `expired` |
| `waitingFor` | Why it has not started; see below |
| `staleAfter` | Optional time after which it expires unstarted |

`purpose` is required. It is what lets a different agent, or the user, judge a waiting run without
the chat that asked for it.

### What changes for agents

- `orx exp run` keeps its options. With a free slot it starts the run at once, as today. Without
  one it answers "queued as Q12, third in line, waiting for a slot on gpu-box" and exits zero.
- `--after <run>` and `--after-ok <run>` queue a follow-up now. This is how "far-restart test, then
  the rate run" stops living in one agent's memory.
- New: `orx queue` lists entries; `orx queue cancel <id>`, `orx queue priority <id> <level>` change
  an agent's own entries. The director may change any entry of its swarm.
- The swarm prompt lines about the limit (`swarm.rs:945`) and the director skill's "keep every slot
  filled" are rewritten: ask for runs when you have them, say why, and the queue does the rest.

### The dispatcher

Runs inside the home, in code. It acts when a run ends, a machine changes state, or the queue
changes, with a slow timer as a safety net.

1. Take waiting entries in order: user's manual order, then priority, then age.
2. For each, find a machine that fits: state allows new runs, enough free slots and GPUs, healthy,
   and the measured check passes (Part 2).
3. Start the first entry that fits. An entry that does not fit does not block later ones.
4. Guard against being overtaken forever: once an entry has been passed over five times, the
   machine it needs stops taking smaller entries until it has started.
5. Before starting, re-check the entry: experiment still exists and is not archived; dependencies
   are met. A failed "ended well" dependency puts the entry on hold and tells its owner.

### Waking agents

- No agent turn is spent to fill a slot.
- The headroom wake stays only for the case "free slot, empty queue, for longer than a grace
  period". It then asks for a queue entry, not a launch.
- A run's result still wakes its owner, as today.

### Reasons for waiting

Each waiting entry carries exactly one, shown to the user and returned to agents:

`no free slot on <machine>` · `no free GPU on <machine>` · `<machine> is held` ·
`<machine> is unreachable since <time>` · `<machine> is busy with other work (GPU memory in use)` ·
`waiting for run <id>` · `held: run <id> failed` · `held by you` · `swarm is paused` ·
`over this swarm's share`

### The swarm limit

`max_concurrent_runs` stays in the swarm's settings and becomes its share: the most slots this
swarm may occupy at once. Capacity itself belongs to the machines. When a swarm ends, its waiting
entries are held, not dropped.

### Where the queue is stored

In the store, as new tables added by fork migrations: `run_queue`, `machines`, `scheduler_events`.

- Fork migrations are numbered from `9001`. Upstream numbers its own from `0000` upward, so the two
  never collide in a merge, and upstream's later migrations still apply to a store that already has
  the fork's.
- They only add tables. No upstream table is changed.
- The first start with a fork migration copies `store.db` to `store.db.before-fork-<date>` first.
- Going back to the official app means dropping the fork tables and their migration rows. A small
  `orx` command for that is part of stage 1, so the way back exists from the start.
- The saved app copies in `~/openresearch-backup-*` from before stage 1 can no longer open the store.
  Rolling back past stage 1 needs the store copy as well.

`scheduler_events` records every change with its reason. It answers "why did this run go there, and
when", and it is what recovery replays (Part 5).

## Part 2: machine registry

### What a machine has

| Field | Meaning |
|---|---|
| `id` | Stable identity, independent of how the home reaches it |
| `reach` | How this home reaches it: local, or an ssh alias |
| `has` | What the machine has: cores, memory, each GPU with its memory. Read from the load sample |
| `dedicated` | What orx may use of that: cores, memory, which GPUs. Set by the user; default all GPUs, all memory and cores on a worker, half on a machine the user also works on |
| `slots` | Runs it may hold at once. Default 1; the user sets it |
| `state` | `open`, `held` (no new runs, running ones finish), `offline` (planned) |
| `health` | `ok`, `unreachable since`, `asleep suspected`, `needs sign-in` |
| `lastSeen` | Last successful answer from its host program |

The stable `id` matters for Part 5: when the home moves, "the Mac" changes from local to an ssh
alias, and "gpu-box" may change from an ssh alias to local, while runs keep pointing at the same
machine.

The registry covers machines orx places runs on itself: this machine and ssh hosts. Slurm,
Kubernetes and the cloud backends have their own queues. For them orx keeps only an optional limit
on runs in flight and passes the rest through.

### Available and dedicated

The user decides per machine how much of it orx may use. Three figures are kept apart and shown side
by side:

- **Has**: what the machine physically has.
- **Dedicated**: the part the user gives to orx.
- **In use**: what orx's runs hold right now, and next to it what the machine measures in total, so
  load from other programs is visible.

How the dedicated part is divided:

- A run that states nothing gets one slot: an equal share of the dedicated cores and memory, and no
  GPU.
- A run may state cores, memory and GPUs. The dispatcher starts it only where that much of the
  dedicated part is free.
- GPUs are assigned, not only counted. The run sees just its own GPUs through `CUDA_VISIBLE_DEVICES`,
  so two runs cannot land on the same one.
- Cores and memory are passed to the run as `ORX_CPUS` and `ORX_MEMORY` and are bookkeeping in the
  first version. Hard limits on Linux workers are a later option.

### The measured check

Declared needs are bookkeeping; a run can still use more. Before a start, the dispatcher takes a
load sample and refuses the machine when:

- a GPU the run would get has less than 90% of its memory free, or
- on a machine the user also works on, load is above a threshold the user sets.

A refusal sets the waiting reason and is retried on the next event.

### Controls

- Change what a machine dedicates to orx, and its slots.
- **Hold**: no new runs start; running ones finish. Cancel at any time.
- **Take offline**: hold, then signal running runs to stop, wait a bounded time, and put resumable
  ones back at the front of the queue. Non-resumable ones are listed first so the user can decide.
- **Bring back**: state returns to open.

## Part 3: run durability

### 3a. Checkpoint convention

A convention the run script follows, taught in `orx-experiment-runs`:

- orx gives each run `ORX_CHECKPOINT_DIR`, stable across restarts of the same run, and
  `ORX_ATTEMPT`.
- At start, look for a checkpoint there and continue from it.
- Save at a fixed cadence. Write to a temporary file, then rename. Keep the last few.
- Keep the stop-signal handler quick; do not write a full checkpoint in it.
- Declare the run `--resumable` when it does all of this.

This is worth having whoever restarts the run: a rerun then continues instead of
starting over.

### 3b. Results come home

- While a run is active, the home copies `ORX_CHECKPOINT_DIR` and the run's output directory back at
  an interval, and once more at the end.
- A size limit per run, with a notice when exceeded, keeps one run from filling the home's disk.
- A restart on another machine first pushes the latest copy to it.

Copy-back needs no new service and nothing leaves the user's machines. A shared folder or a storage
bucket are alternatives if the copies become too large.

### 3c. Noticing a silent machine

The wrapper already runs beside every run. It gains a small heartbeat file, rewritten every 30
seconds, holding the wall-clock time, a monotonic time and the time of the run's last output.

- **Asleep**: wall clock and monotonic clock disagree by more than a minute. The wrapper records the
  gap; the home reports "machine slept from … to …".
- **Unreachable**: the home gets no answer. After 10 minutes the user is told, not only the owning
  chat.
- **Quiet**: the machine answers and the process lives, but the run has produced no output for longer
  than three times its usual interval and at least 15 minutes. Shown as "quiet since …"; never acted
  on automatically, because slow is not dead.

The home itself falling asleep cannot be noticed by the home. Part 5 covers that.

### 3d. Failure causes

| Cause | How it is known | What happens |
|---|---|---|
| Machine lost | Unreachable for 10 minutes, or boot id changed | The user is told and offered a restart; see 3e |
| Machine taken offline | The user's action | The user chooses per run, in the same step |
| Code failed | Non-zero exit | Never restarted; the owner is told |
| Cancelled | A cancel request | Nothing |

A restarted run keeps one identity. Each attempt is its own run row; the queue entry links them and
gives them one checkpoint directory. The run list shows them as one run with attempts.

### 3e. Restart only when the user agrees

Decided 2026-12-25: orx never restarts a run by itself, on the same or another machine.

- When a run's machine is lost, the user gets a notice naming the run, how long it has been silent,
  whether it is resumable, and which machine has room for it.
- The notice has one action, "Restart on <machine>". Only the user can take it. Agents and the
  director can ask for it on the board; they cannot do it.
- Agreeing marks the old attempt as replaced and puts the run at the front of the queue. If the old
  machine comes back, orx cancels the old attempt as soon as it answers, before anything else.
- Until that cancel lands, a machine that was only asleep may run the old attempt for a short while
  next to the new one. The notice says so. Both write to their own run directory; only the new
  attempt's results are kept.
- A non-resumable run can be restarted the same way; the notice says it starts from zero.

There is no time limit that stops a run by itself, and no `--restart-elsewhere` flag. This removes
the worker-side kill the earlier draft needed.

## Part 4: externalised agent state

The aim: a new agent, given only what is stored, can take over any member's or the director's work.

### Where each kind of knowledge lives

| Knowledge | Lives in | Status |
|---|---|---|
| Goal, state, results, findings, sources | Record | exists |
| What should run next, and why | Queue entries with `purpose` | Part 1 |
| What is running, and who owns it | Store | exists |
| Standing duties | Record, new section | new |
| Decisions and their reasons | Record, new section | new |
| Who works on what | Board, and each member's role | exists |
| Questions waiting on the user | Record | exists |

### Additions to the record

```
## Duties
### T1: Keep the Kaggle submission in step with the best store total
Owner: director
Until: the competition closes

## Decisions
### D4: Stopped maintaining the HTML dashboard
Why: the Findings tab shows the same from this record.
Replaces: D1
```

A duty that is not in the record is not a duty. Dropping one is a decision with a reason. This is
what would have ended the dashboard habit.

### The record is checked against reality

`orx research check` gains checks that need the store:

- a run id named in `Rests on:` or `Measured:` exists;
- every finished run of the last period is either referenced or listed as not used, with a reason;
- `## Next` names queue entries by id, and each exists;
- every waiting queue entry has a purpose.

### Start fresh from the record

One action, for any chat, from the chat menu and for swarm members from the swarm view:

1. If the agent can still answer, it gets one turn: "bring the record up to date and write your
   handoff note". Skipped when the agent is gone.
2. orx builds the starting context from stored things only: role, record, the member's waiting queue
   entries and running runs, its duties, open questions, the latest board posts and the handoff
   note.
3. A new agent session starts in the same chat. The chat keeps its id, its swarm membership and its
   runs.

Steps 2 and 3 reuse what a model switch already does. The difference is the source: stored state
instead of a summary of the old context.

It can also run by rule: when a chat passes a set share of its context window or a set number of
turns. Off by default.

### The director

- Filling slots moves to the dispatcher, so a stalled director no longer idles the machines.
- Check-ins are already timed by code.
- The director's knowledge is the board, the record and the queue, so "start fresh" applies to it
  like to any member.
- A director out of quota is switched to another model with the existing switch.

### Takeover test

A cheap test of whether the stored state is enough: now and then a fresh, small agent gets only the
starting context from step 2 and is asked what it would do next and what is unclear. Its "unclear"
list goes to the owner as things missing from the record. Optional; build after the rest of Part 4.

## Part 5: home mobility

### What "full information" is

| Part | Where | Copied? |
|---|---|---|
| Store | `store.db` | Yes, with SQLite's online backup, never a plain file copy |
| Queue, machines and scheduler events | in the store | Yes, with the store |
| Artifacts, logs, attachments, cost log | data directory | Yes |
| Project repositories and worktrees | `repos/`, `worktrees/`, or the user's own folders | Yes, as git plus uncommitted files |
| Settings | `settings.json` | Yes, except machine-specific entries |
| Agents' own session files | outside orx | No; rebuilt by "start fresh" |
| Agent sign-ins, ssh keys, API keys | outside orx | Never copied; each home signs in itself |

### Level 1: standby copy

- The home copies everything marked "yes" to one or more other machines at an interval, default 10
  minutes.
- Settings show each standby and the age of its copy. An old copy raises a notice.
- A standby does nothing with its copy. There is one writer.

This alone answers "the Mac's disk died": at most 10 minutes of bookkeeping are lost, and runs on
the workers are untouched.

### Level 2: planned move

Moving the home is one action for the user: **Settings, Home, "Hand off to <machine>"**. One click
starts it and it runs through by itself, showing each step. Handing back is the same action from the
other side.

What one click cannot do is sign an agent in. Each agent needs to be signed in once on every machine
that may become the home. The action checks this first and lists what is missing instead of starting.

Expect minutes, not seconds: running agent turns are allowed to finish and the last copy has to
complete. Runs on the workers are not interrupted.

The steps behind the click:

1. Check the target: orx installed and same version, each agent signed in there, the workers
   reachable from there, enough disk.
2. Pause swarms, hold the queue, let running turns end.
3. Final copy.
4. The old home writes "moved to <machine>" and stops acting; it stays readable.
5. The new home starts with the copy, takes over the machines, and reconnects to the unfinished runs
   through each machine's stable id.
6. Each chat starts fresh from the record on the new home (Part 4), since the agents' own session
   files did not move.
7. Swarms resume, the queue is released.

The Mac then connects to the new home with the existing "Connect to remote".

### Level 3: recovery after the home is lost

1. On the standby, the user chooses "Take over as home".
2. It starts from its last copy and replays the scheduler events it has.
3. It asks every worker for its run directories. A run the copy does not know is adopted: its
   `launch.json` names the project, experiment and queue entry. This closes the gap between the
   last copy and the loss.
4. Chats start fresh from the record.

### Two homes must never both act

Each home has a counter that rises with every move or takeover. Each worker's host program stores
the highest it has seen and refuses launch and cancel requests from a lower one. An old home that
comes back online is told it has been replaced and goes read-only.

### What this is not

Not several homes writing at once. "Multiple copies" means one home that writes and any number of
standbys that can take over. Reading from another machine already works through "Connect to
remote".

### The simplest strong setup

Home on the always-on Linux box, the Mac as a window onto it, and the Mac as the standby. The home
then never sleeps, which also removes the one failure Part 3 cannot notice.

## What the user sees

### Compute view (new tab)

- One block per machine: state, health and last seen; what it has, what is dedicated and what is in
  use, for cores, memory and each GPU; the runs on it; and controls (dedicated share, slots, hold,
  take offline, bring back).
- The queue: order, what, who asked, purpose, reason for waiting. Drag to reorder; hold, release and
  cancel per entry.
- A short history from the event log: what started where, and why.
- Three figures over the chosen period: slot-hours idle while entries waited, average wait, and
  slot-hours spent on runs that failed or were cancelled.

Tables use `DataTable`. The Usage tab's live machine load is reused, not rebuilt.

### Elsewhere

- Run list: attempts under one run; "quiet since", "machine slept" and "unreachable" as states.
- Notices to the user for: machine unreachable for 10 minutes, a run moved to another machine, a
  standby copy that is old, a queue entry held because its dependency failed.
- Findings tab: Duties and Decisions sections.
- Settings: where the home is, the standbys and the age of their copies, "Move home", "Take over".
- Chat menu and swarm view: "Start fresh from the record".

## Build order

Each stage is usable when it lands. Tests are e2e specs, per the repo's rules.

| # | Stage | Needs | Serves |
|---|---|---|---|
| 1 | Queue, dispatcher, `orx queue`, queue-aware `orx exp run`, headroom wake only on empty queue | | G1, G3 |
| 2 | Machine registry with slots and state; hold | 1 | G1, G2 |
| 3 | Compute view | 1, 2 | G1 |
| 4 | Checkpoint convention in the skill; `ORX_CHECKPOINT_DIR`; copy-back | | G2 |
| 5 | Heartbeat, sleep and quiet detection, notices to the user | | G2 |
| 6 | Duties and Decisions in the record; record checked against runs and queue | 1 | G3 |
| 7 | Start fresh from the record | 6 | G3 |
| 8 | Standby copy | 1 | G4 |
| 9 | Measured check; placement by the dispatcher; follow-up dependencies | 2 | G1 |
| 10 | Take offline; failure causes; restart offered to the user, never automatic | 2, 4, 5 | G2 |
| 11 | Stable machine ids across homes; planned move | 2, 7, 8 | G4 |
| 12 | Home counter on workers; recovery with adoption of unknown runs | 11 | G4 |
| 13 | Takeover test; start fresh by rule | 7 | G3 |

Stages 1 to 3 are the first milestone. Stages 4 to 8 are small and independent and can follow in any
order. Stages 11 and 12 are the largest and carry the most risk.

## Decisions needed

Each is costly to undo once work depends on it.

| # | Decision | Recommendation |
|---|---|---|
| 1 | Where the queue is stored | **Decided:** in the store, fork migrations from `9001`. |
| 2 | New agent commands: `orx queue …`, and `--after`, `--resumable` on `orx exp run` | **Decided:** as listed. `orx exp run` stops refusing and starts queueing. |
| 3 | Where checkpoints and outputs are kept | Copied back to the home. |
| 4 | New record sections `## Duties` and `## Decisions` | As shown in Part 4. |
| 5 | Additions to the host program: heartbeat file, time limit, home counter | Optional fields only. Offer the heartbeat upstream; it is useful without the rest. |
| 6 | Whether the home moves to the Linux box | Yes, once stage 11 exists. Until then, stage 8 with the Linux box as standby. |
| 7 | Default slots per machine | **Decided:** 1, with the dedicated cores, memory and GPUs set per machine by the user. |

## Open and unverified

- Whether every agent the user relies on runs without a desktop on Linux. Claude Code and Codex
  should; Antigravity is not checked. This decides whether the home can move at all.
- How many absolute paths the store holds. Each one needs mapping in a move. Not counted yet.
- Whether a `.orx` import keeps chats continuable or only readable. Not checked; the planned move
  does not depend on it.
- What happens today when two runs land on one ssh machine at once. Not checked.
- How much of the wake-up cost the queue removes. Not measured.
- No verified evidence was found for: telling a stalled run from a slow one, the display side of a
  queue, fairness between agents, externalised agent state, or the director as a single point of
  failure. Parts 3c, 4 and the Compute view are design judgement, not findings.

## Not building

- Several homes writing at once.
- Fair-share accounting and per-agent quotas. Priority, age and the user's order are enough for a
  handful of agents.
- Stopping a running run to make room for another.
- Hard limits on cores and memory, and expected durations. Cores and memory are bookkeeping first.
- Automatic early stopping of weak runs. Flags on runs exist; revisit after the Compute view shows
  where compute is wasted.

## Evidence

Two research passes on 2026-12-25. Claims below survived a three-way check; the mapping onto orx is
this document's inference.

| Design element | Shown by |
|---|---|
| Runs past capacity wait and start by themselves | [Task Spooler](https://github.com/justanhduc/task-spooler), [SkyPilot job queue](https://docs.skypilot.co/en/v0.6.0/reference/job-queue.html) |
| Capacity per machine and per GPU, with declared needs | [Kueue](https://kueue.sigs.k8s.io/docs/concepts/cluster_queue), [Ray](https://docs.ray.io/en/master/ray-core/tasks/resources.html) |
| Declared needs do not limit real use; check measured GPU memory | Ray, Task Spooler |
| The queue picks the machine; a pin stays possible | Task Spooler, [SkyPilot pools](https://docs.skypilot.co/en/latest/examples/pools.html) |
| Priority, then age; later entries that fit may start first | Kueue, SkyPilot |
| Hold and drain a machine, reorder, change slots | Kueue, Task Spooler, [HTCondor drain](https://htcondor.readthedocs.io/en/lts/man-pages/condor_drain.html) |
| Follow-up runs with a dependency | Task Spooler |
| Restart loses progress unless the run saves and reloads | [SkyPilot managed jobs](https://docs.skypilot.co/en/latest/examples/managed-jobs.html), [Ray Train](https://ray.readthedocs.io/en/master/train/user-guides/fault-tolerance.html), [Mila](https://docs.mila.quebec/examples/good_practices/checkpointing/index.html) |
| Checkpoints off the worker; write then rename; keep several | [SkyPilot training guide](https://docs.skypilot.co/en/latest/reference/training-guide.html), Mila |
| One identity across restarts | Mila |
| Machine loss retried and not counted; code failure not retried | [Kubernetes pod failure policy](https://kubernetes.io/docs/tasks/job/pod-failure-policy), SkyPilot, Ray Train |
| A time limit both sides act on before restart elsewhere | [HTCondor job lease](https://htcondor.readthedocs.io/en/24.0/users-manual/special-environment-considerations.html) |
| Structure, not prompts, fixes coordination | [MAST](https://arxiv.org/abs/2503.13657), [CuisineWorld](https://arxiv.org/html/2504.02051v2), by analogy |
