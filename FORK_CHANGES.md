# Fork changes

What this fork ([KrisEhl/OpenResearch](https://github.com/KrisEhl/OpenResearch)) changes on top of upstream [alphaXiv/OpenResearch](https://github.com/alphaXiv/OpenResearch), newest first. Each entry links the commit that carries it. All of it lives on `main`, which is what the installed app is built from.

Base: upstream `main` at [`66a48da9`](https://github.com/alphaXiv/OpenResearch/commit/66a48da9) (2026-12-30, v0.3.0).

## Running the fork

`/Applications/OpenResearch.app` is built from this checkout, with auto-update off so upstream canaries don't replace it.

```sh
node scripts/build-host.mjs                 # all four orx-host targets; Linux remotes need them
pnpm -C ui build
ORX_EMBED_HOST_DIR=target/host-binaries bash scripts/build-macos-app.sh
```

To swap the new bundle in without stopping agents, move `dist/OpenResearch.app` over the installed app, `kill -USR2` the `up --app-window` server, wait for it to exit, SIGTERM its window process, and `open` the app. The new server must start within 5 minutes to adopt the agents the keepers hold.

## Working on this fork

- **Everything lives on `main`,** which is also what the installed app is built from. Commit straight to `main`; the fork uses no other branches.
- **Take upstream by merging, not rebasing,** so the commit links in this file stay valid. After a merge, update the "Base" line above.
- **Every fork change gets a row and a section below,** in a `chore:` commit after the change's own commit, which it links.
- **Never use "Update now" in Settings and never turn auto-update back on.** Either installs an upstream build over the fork.
- **A fork store migration takes a number far above upstream's** (9001 and up) and only creates its own tables. Diesel applies every migration the file lacks, whatever was applied before, so upstream's next ones still run. Once a fork migration has run, a build without it refuses to open the store, so the official app can no longer use this database. The first start with a fork migration keeps the store as it was in `store.db.before-fork`.
- **A change in what agents see or are refused goes behind a setting that is off by default.** The e2e suite and upstream's behaviour stay as they are, and the setting is the off switch.
- **Every table in a tab is built on the shared table,** `ui/src/components/ui/DataTable.tsx`. `DataTable` takes a `name`, the columns and the rows, and gives click-to-sort headers and resizable columns, both remembered per `name`. A column sorts when it has a `sort` function returning the value to order by. A table that needs its own body (virtual rows, live rows) calls `useDataTable` for the header, the sorted rows and the column widths and renders its rows itself, as `run/blocks/Table.tsx` does. Never write a `<table>` with its own header, sort or resize handle; a table too small to need them (two-row strips) says so in its change.
- **Before swapping a new build in,** move the installed app to a backup folder outside the repo, so the previous build can be put back.
- **To try a command as an agent would without the app:** `node dev.ts`, then run `target/debug/orx` with `ORX_DATA_DIR`, `XDG_CONFIG_HOME` and `ORX_CACHE_DIR` pointing into `.dev/` as `dev.ts` sets them, and `ORX_CHAT_SESSION_ID` set to a chat created through `POST /api/chat/sessions`.
- **The e2e suite needs Playwright's browser once:** `pnpm --dir e2e exec playwright install chromium-headless-shell`.
- **The full description of every fork feature and the follow-up work** is in [docs/fork/](docs/fork/README.md).
- **The design for scheduling, machine loss, agent context and moving the home** is in [COMPUTE_AND_RESILIENCE_DESIGN.md](COMPUTE_AND_RESILIENCE_DESIGN.md), with what is built so far at its top.
- **Design notes for the research view** are in [RESEARCH_VIEW_REQUIREMENTS.md](RESEARCH_VIEW_REQUIREMENTS.md): what orx stores today, what the view needs, and what was decided.

## Changes

| Date | Change | Commit |
| --- | --- | --- |
| 2026-12-30 | Bypass permissions reaches an Antigravity turn already running | [`4c5e7448`](https://github.com/KrisEhl/OpenResearch/commit/4c5e7448) |
| 2026-12-30 | Progress credits an experiment with the gain its own runs report | [`50b4da68`](https://github.com/KrisEhl/OpenResearch/commit/50b4da68) |
| 2026-12-30 | A chat whose swarm ended reads the board of the swarm running now | [`ee7ce312`](https://github.com/KrisEhl/OpenResearch/commit/ee7ce312) |
| 2026-12-30 | Merged upstream main at `66a48da9` | [`08738fcc`](https://github.com/KrisEhl/OpenResearch/commit/08738fcc) |
| 2026-12-27 | The home moves to another machine | [`ac50c08f`](https://github.com/KrisEhl/OpenResearch/commit/ac50c08f) |
| 2026-12-27 | Standby copies of the store and data folder | [`3d7db7d1`](https://github.com/KrisEhl/OpenResearch/commit/3d7db7d1) |
| 2026-12-27 | A chat starts fresh from the research record | [`3d7db7d1`](https://github.com/KrisEhl/OpenResearch/commit/3d7db7d1) |
| 2026-12-27 | The record holds duties and decisions and is checked against runs | [`3d7db7d1`](https://github.com/KrisEhl/OpenResearch/commit/3d7db7d1) |
| 2026-12-27 | Checkpoints, stuck runs and restart by the user only | [`3d7db7d1`](https://github.com/KrisEhl/OpenResearch/commit/3d7db7d1) |
| 2026-12-27 | Runs go to any machine with room and stop when hours end | [`63895ad7`](https://github.com/KrisEhl/OpenResearch/commit/63895ad7) |
| 2026-12-27 | Runs queue for cores and GPUs per machine | [`3d7db7d1`](https://github.com/KrisEhl/OpenResearch/commit/3d7db7d1) |
| 2026-12-24 | Merged upstream v0.3.0 | [`46cf9b45`](https://github.com/KrisEhl/OpenResearch/commit/46cf9b45) |
| 2026-12-22 | Every table in a tab sorts and resizes | [`56015a23`](https://github.com/KrisEhl/OpenResearch/commit/56015a23) |
| 2026-12-22 | Progress chart zooms by value and remembers its view | [`56015a23`](https://github.com/KrisEhl/OpenResearch/commit/56015a23) |
| 2026-12-22 | Side panel tabs can be reordered | [`112bdefb`](https://github.com/KrisEhl/OpenResearch/commit/112bdefb) |
| 2026-12-22 | Shortcut steps through working chats and the inbox | [`112bdefb`](https://github.com/KrisEhl/OpenResearch/commit/112bdefb) |
| 2026-12-21 | Cost tab shows where agent work goes | [`112bdefb`](https://github.com/KrisEhl/OpenResearch/commit/112bdefb) |
| 2026-12-21 | orx logs every command, retry and tool time | [`112bdefb`](https://github.com/KrisEhl/OpenResearch/commit/112bdefb) |
| 2026-12-21 | A run can require a clean research record | [`112bdefb`](https://github.com/KrisEhl/OpenResearch/commit/112bdefb) |
| 2026-12-21 | Findings tab over a project's research record | [`112bdefb`](https://github.com/KrisEhl/OpenResearch/commit/112bdefb) |
| 2026-12-21 | A project can name its main metric | [`586a3d16`](https://github.com/KrisEhl/OpenResearch/commit/586a3d16) |
| 2026-12-21 | Progress tab lists every experiment | [`539cc127`](https://github.com/KrisEhl/OpenResearch/commit/539cc127) |
| 2026-12-21 | Side panel hides, Settings closes | [`1382d8ab`](https://github.com/KrisEhl/OpenResearch/commit/1382d8ab) |
| 2026-12-21 | A run can require a Learned line on earlier experiments | [`a44516c0`](https://github.com/KrisEhl/OpenResearch/commit/a44516c0) |
| 2026-12-19 | Model picker shows usage left per model | [`98eea9f8`](https://github.com/KrisEhl/OpenResearch/commit/98eea9f8) |
| 2026-12-19 | Companion chats rejoin the sidebar once their swarm ends | [`75ffe202`](https://github.com/KrisEhl/OpenResearch/commit/75ffe202) |
| 2026-12-19 | Queued agent switch no longer waits on the usage limit it escapes | [`161a1533`](https://github.com/KrisEhl/OpenResearch/commit/161a1533) |
| 2026-12-19 | Antigravity plan usage in percent | [`7d2626fa`](https://github.com/KrisEhl/OpenResearch/commit/7d2626fa) |
| 2026-12-19 | SSH runs keep their host awake | [`5129d64e`](https://github.com/KrisEhl/OpenResearch/commit/5129d64e) |

### Bypass permissions reaches an Antigravity turn already running

Antigravity only skips its prompts when it is started with its skip flag, and orx starts it once per chat. Switching a chat from "Ask for approval" to "Bypass permissions" during a turn therefore changed nothing until the next turn: every command of the running turn still asked. A helper started by a chat on Auto begins on "Ask for approval", because Antigravity has no mode in between, so this is the first thing a user hits with a Gemini helper. Now orx answers the pending and following prompts of the running turn itself once the chat is on Bypass, as it already did for the other agents that speak the same protocol. Plan mode still asks.

Files: `crates/agents-acp/src/driver/cards.rs` (`approve_permissions`), `e2e/tests/antigravity.spec.ts`.

### Progress credits an experiment with the gain its own runs report

On a main metric that is a shared total, the Progress list compared each experiment's latest total with the best before it, so an experiment that won something read "Discarded" once the total had moved on, and one that won nothing took credit for what others merged. A view can now mark a signal with `gain-of="<main metric>"`: the run reports how much it improved the total itself. The Progress tab finds that signal without any setting, sums it over an experiment's runs, and uses it for the Gain column, the Kept or Discarded status, the dots and the hover card. Experiments with no such report keep the old comparison. The agents' view guide tells them when to declare it.

Files: `crates/runs/src/view.rs` (`gain-of`), `shipped-prompts/skills/orx-experiment-runs/references/view.md`, `ui/src/components/runs/ExperimentsClimb.tsx` (`ownGain`, `won`, `delta`), `ui/src/api/runMonitorTypes.ts`, `ui/messages/*.json` (`experiments_climb_own_gain`), `e2e/tests/progress-chart.spec.ts`.

### A chat whose swarm ended reads the board of the swarm running now

A chat that directed a swarm kept that role for good. When the user started the next swarm from it, orx made a separate Director chat, and the first chat's `swarm_read`, `swarm_who` and `swarm_questions` went on showing the finished swarm. Now a chat whose own swarm has stopped or completed counts as an observer while another swarm in its project is running or paused: those tools show that swarm, and the chat no longer gets the old swarm's Director playbook. With no other live swarm it keeps its Director role. A `swarmId` from another project is refused. To talk to the new Director, a chat uses `send`, `read` and `status` with the Director chat's id, as before.

Files: `crates/chats/src/swarm.rs` (`directed_swarm`, `resolve_swarm_for_reader`), `crates/chats/src/commands/tools.rs` (`access`), `crates/chats/src/playbook.rs`, `e2e/tests/swarm-director.spec.ts`.

### Merged upstream main at `66a48da9`

Upstream `main` up to `66a48da9`: the `ui/src` folder layout (`api/`, `components/<area>/`, `hooks/`, `mutations/`, `queries/`, `utils/`), the `ssh` crate split out of `remote` (now `remote-app`), the run crates' boundaries, live events on one listener, and stricter lint behind `pnpm lint` and `pnpm lint:rust`. The fork's run code uses the `ssh` crate, its UI files moved into the new layout, and its tests call the typed `orx.call`. On this Mac, four of upstream's new upgrade tests (rented box, Kubernetes, Modal, Modal GPU) fail on untouched upstream too. Two tests failed because of the fork and were fixed the same day: the "work is still running" dialog did not recognise a run being started, because the fork's launch route is `/api/runs/request`, and a failed poll of the run queue showed as an alert above the chat, where the run banner uses a status line.

### The home moves to another machine

`orx home hand-off ssh:<machine>`, or "Hand off" next to an ssh standby in Settings, Compute: orx makes a last standby copy, the machine takes over from it and this computer stops starting runs. `orx home take-over` on a machine that holds a standby copy does the same after the old home is lost. Paths in the store are rewritten with the data-folder repair upstream already has, and each chat's agent starts a new session from what is stored. Every home has a counter, kept in the store and in `~/.orx/home.json` on the machines it uses; a home that sees a higher one stops starting runs and copies until the user runs `orx home claim`. The target needs this fork's orx: `node scripts/install-fork-remote.mjs <machine>` builds and installs it. Agent sign-ins and keys are never copied. Runs still going on the old home's own computer block a hand-off.

Files: `crates/runs/src/commands/home.rs`, `crates/orx/src/commands/home.rs`, `crates/chats/src/switch.rs`, `crates/ssh/src/lib.rs`, `scripts/install-fork-remote.mjs`, `ui/src/components/settings/Standbys.tsx`, `e2e/tests/standby.spec.ts`.

### Standby copies of the store and data folder

`orx standby add ssh:<machine>` or a folder, also under Settings, Compute. Every 10 minutes orx copies a snapshot of the store, `settings.json`, the data folder and project folders outside it (without what their `.gitignore` leaves out). Only the user sets it; an agent is refused. Needs `rsync` on both sides.

Files: `crates/runs/src/commands/standby.rs`, `crates/orx/src/commands/standby.rs`, `ui/src/components/settings/Standbys.tsx`, `e2e/tests/standby.spec.ts`.

### A chat starts fresh from the research record

`/fresh` in a chat, or the button in a swarm member's chat header: the agent gets one turn to bring `research.md` up to date and write a handoff note, then the chat continues in a new agent session told to read the record, the note, the queue and its runs. `/fresh-now` skips the first turn. The chat keeps its id, its runs and its place in a swarm.

Files: `crates/chats/src/fresh.rs`, `crates/chats/src/switch.rs`, `crates/chats/src/handoff.rs`, `ui/src/components/chat/ChatPanel.tsx`, `ui/src/components/chat/Message.tsx`, `e2e/tests/fresh.spec.ts`.

### The record holds duties and decisions and is checked against runs

`research.md` gains `## Duties`, `## Decisions` and `## Runs not used`, shown in the Findings tab. `orx research check` and the launch refusal now also read the store: a finding that rests on an unknown run and a `Q<n>` under Next that is not in the queue are problems; a finished experiment no finding rests on is a note.

Files: `crates/projects/src/research.rs`, `crates/runs/src/commands/record.rs`, `ui/src/components/files/FindingsTab.tsx`, `shipped-prompts/skills/orx-research-record/SKILL.md`, `e2e/tests/fresh.spec.ts`.

### Checkpoints, stuck runs and restart by the user only

Every queued run gets `ORX_ATTEMPT` and `ORX_CHECKPOINT_DIR`, a folder that outlives the run; `orx exp run --resumable` says the run continues from it, and for an ssh machine the folder is copied home every 10 minutes. A run whose machine is unreachable for 10 minutes, lost or held is listed as stuck in the chat's runs list and its chat is told once; a run with no log output for 15 minutes is listed as quiet. orx never restarts a run. The user does, with "Restart on <machine>" or `orx queue restart`; an agent is refused.

Files: `crates/runs/src/commands/durable.rs`, `crates/runs/src/env.rs`, `crates/compute/src/adapters/ssh.rs`, `ui/src/components/runs/QueuedRuns.tsx`, `shipped-prompts/skills/orx-experiment-runs/references/resumable.md`, `e2e/tests/queue.spec.ts`.

### Runs go to any machine with room and stop when hours end

`orx exp run --any-machine` says the run needs nothing that only one machine has. When the machine it names is held, off, unreachable or full, orx starts it on another machine that fits: this computer or an ssh machine whose cores (and GPUs, if the run needs them) orx has read. A machine never used for a run is not a candidate. The run command's reply, or a `[QUEUE]` message for a run that waited, names the machine. Hold a machine in Settings, Compute to keep such runs off it.

A machine with hours has a switch "Stop runs at the end", off by default. On, orx stops every run on that machine once its hours are over, after one more copy of a resumable run's checkpoints. The run shows with the stuck runs as stopped, its chat is told, and only the user restarts it; a restart on the same machine waits for its hours. Migration `9002` adds `machines.stop_at_end` and `run_queue.stopped_for`.

Files: `crates/runs/src/commands/queue.rs` (`fits`, `placed_text`), `crates/runs/src/commands/durable.rs` (`stop_at_hours_end`), `crates/store/migrations/9002_fork_stop_at_end/`, `crates/compute/src/backend.rs`, `ui/src/components/settings/RunMachines.tsx`, `e2e/tests/queue.spec.ts`.

### Runs queue for cores and GPUs per machine

With `queueRuns: true` in settings, `orx exp run` queues a run that cannot start and orx starts it when its machine has the cores and GPUs it asked for (`--cpus`, `--gpus`), in order, with `--after`, `--after-ok` and `--priority`. `orx queue` lists and changes the queue. Settings, Compute, "Room for runs" sets per machine the cores and GPUs orx may use, the hours it is on and a start switch. Off, a run that cannot start is refused as before; cores, GPUs and hours apply either way. The store gains the tables `run_queue`, `machines`, `scheduler_events`, `standbys` and `home_state` in migration `9001`, and a copy is kept as `store.db.before-fork` before it first runs.

Files: `crates/runs/src/commands/queue.rs`, `crates/runs/src/db/queue.rs`, `crates/store/migrations/9001_fork_run_queue/`, `crates/orx/src/commands/queue.rs`, `ui/src/components/settings/RunMachines.tsx`, `ui/src/components/runs/QueuedRuns.tsx`, `e2e/tests/queue.spec.ts`.

### Cost tab shows where agent work goes

A per-project tab (Cmd+Shift+K) built only from what orx already stores: turns, failures, retries, time and tokens (in, cached, not cached, out) by who started the turn, by chat and by model; the turns spent keeping the research record, starting or stopping research between messages, or hitting a refused launch; tool calls and `orx` commands with their timing; and the latest failures with their error text. Agents supply nothing and nothing leaves the machine. The tab's open state lives in localStorage, because the saved tab kinds are a shipped contract.

Files: `crates/orx/src/commands/up/cost.rs`, `crates/turns/src/db/cost.rs`, `ui/src/components/runs/CostTab.tsx`, `ui/src/api/api.ts`, `ui/src/utils/workspaceState.ts`, `ui/src/utils/workspaceTabs.ts`, `e2e/tests/findings.spec.ts`.

### orx logs every command, retry and tool time

Each `orx` command run from a chat is appended to `<data dir>/cost-log/YYYY-MM.jsonl` with its name, duration, outcome and error text; arguments are left out because they can hold secrets. Each retry of a turn is logged there with its reason, which the store drops once the turn recovers. Tool calls carry `startedAt` and `endedAt`, stamped when orx saves the message. The log is a file and not a store table on purpose: a build refuses a store with a migration it does not know, which would lock the official app and older fork builds out of the data.

Files: `crates/system/src/cost_log.rs`, `crates/orx/src/main.rs`, `crates/turns/src/ctx.rs`, `crates/agents-contract/src/transcript.rs`.

### A run can require a clean research record

With `requireResearchRecord: true` in settings, a chat cannot launch a run while the project's `research.md` is missing or has problems. The refusal lists each problem and names `orx research check`, which prints the same list. Off by default.

Files: `crates/projects/src/research.rs`, `crates/runs/src/commands/engine.rs`, `crates/system/src/settings.rs`, `crates/orx/src/commands/research.rs`, `e2e/tests/findings.spec.ts`.

### Findings tab over a project's research record

Agents keep `research.md` at the top of a project's artifacts in a fixed format: goal, what we are doing, where we stand, results, questions for the user, assumptions, findings with what they rest on and what they replaced, next steps, sources and search terms. The Findings tab (Cmd+Shift+D) shows it, flags what is missing or out of date, and lets the user answer a waiting question, which is sent to the open chat. `RESEARCH_VIEW_REQUIREMENTS.md` has the reasoning and what is not built.

Files: `crates/projects/src/research.rs`, `crates/runs/src/commands/record.rs`, `ui/src/components/files/FindingsTab.tsx`, `shipped-prompts/skills/orx-research-record/SKILL.md`, `shipped-prompts/ORX_SYSTEM_PROMPT.md`, `e2e/tests/findings.spec.ts`.

### Merged upstream v0.3.0

Upstream `main` up to `86e2724f`, which moved the CLI from `src/` to `crates/orx/`, the agent skills to `shipped-prompts/skills/` and the system prompt to `shipped-prompts/ORX_SYSTEM_PROMPT.md`, and deleted `arc/`. `orx research` now has upstream's `start` and `stop` beside the fork's `check`. The fork's Antigravity usage code is replaced by upstream's. The fork's lines on the research record and on `Learned:` moved into the shipped system prompt.

### Every table in a tab sorts and resizes

The Progress list, the tables in a run's report and the CSV viewer share one table: click a column name to sort (again to reverse, a third time for the original order), drag a column's edge to resize it, double-click the edge to reset. Sort and widths are remembered per table on this machine. A cell whose text is cut off shows it in full on hover. The two-row strip preview of a run table has neither.

Files: `ui/src/components/ui/DataTable.tsx`, `ui/src/utils/stored.ts`, `ui/src/utils/overflowTips.ts`, `ui/src/components/runs/ExperimentsClimb.tsx`, `ui/src/components/runs/blocks/Table.tsx`, `ui/src/components/files/CsvTable.tsx`, `e2e/tests/run-monitor.spec.ts`, `e2e/tests/progress-chart.spec.ts`.

### Progress chart zooms by value and remembers its view

Dragging up or down on the Progress chart zooms the value axis, as dragging sideways zooms the experiment axis. Cmd+Z undoes the last zoom. The zoom and the Experiment or Time choice are remembered on this machine.

Files: `ui/src/components/runs/ExperimentsClimb.tsx`.

### Side panel tabs can be reordered

Drag a tab in the side panel to move it, or press Cmd+Option+Shift+Left/Right on a focused tab. The order is saved with the chat's workspace. A file tab opened as a preview stays first.

Files: `ui/src/components/layout/App.tsx`, `ui/src/utils/workspaceTabs.ts`.

### Shortcut steps through working chats and the inbox

Cmd+Option+Down and Up open the next and previous chat in the sidebar: the working chats first, then the inbox. With chats grouped by project, or a project filter on, it follows the listed order. Both are in the app menu. Cmd+Option+Left/Right still switch side panel tabs.

Files: `ui/src/utils/hotkeys.ts`, `ui/src/utils/appMenu.ts`, `ui/src/components/sidebar/Shell.tsx`, `e2e/tests/working-chats.spec.ts`.

### A project can name its main metric

The Progress chart drew whichever headline most experiments shared. A menu on the chart title now picks the project's main metric from the headlines its runs report; it is saved as `mainMetric` in the project's settings. The chart and list then use it, and `orx exp run` refuses an experiment whose view does not lead with that signal, naming the lines to add. Off until a metric is picked. A child experiment inherits its parent's view.

Files: `crates/runs/src/main_metric.rs`, `crates/runs/src/commands/engine.rs`, `crates/projects/src/db/projects.rs`, `crates/projects/src/routes/settings.rs`, `ui/src/components/runs/MainMetricMenu.tsx`, `ui/src/components/runs/ExperimentsClimb.tsx`, `ui/src/components/layout/App.tsx`, `shipped-prompts/skills/orx-experiment-runs/references/view.md`, `e2e/tests/progress-chart.spec.ts`.

### Progress tab lists every experiment

The list under the chart is one table, newest first, with a Status column in place of the Improvements and No result tabs. A handle resizes the list against the chart, column edges resize the columns, and a long metric label is shortened in the header with the full text on hover.

Files: `ui/src/components/runs/ExperimentsClimb.tsx`, `e2e/tests/progress-chart.spec.ts`.

### Side panel hides, Settings closes

The side panel's button says "Hide panel" and a "Show panel" button brings the last tab back; closing a tab selects its neighbour. Settings has a close button and leaves on Escape. The usage popovers are wider.

Files: `ui/src/components/layout/App.tsx`, `ui/src/components/layout/WorkspaceTools.tsx`, `ui/src/components/settings/SettingsPage.tsx`, `ui/src/components/chat/ChatPanel.tsx`, `ui/src/components/chat/UsageMenu.tsx`, `ui/src/components/sidebar/StatusStrip.tsx`.

### A run can require a Learned line on earlier experiments

Agents wrote down why they ran an experiment but rarely what it taught. With `requireLearnedSince` (a time in milliseconds) in `settings.json`, `orx exp run` refuses a chat that has an experiment created since then whose latest run finished and whose description has no `Learned:` line, and names the experiments to fix. Off unless the setting is present; there is no control for it in the app.

Files: `crates/runs/src/learned.rs`, `crates/runs/src/commands/engine.rs`, `crates/runs/src/db/experiments.rs`, `crates/system/src/settings.rs`, `crates/chats/src/swarm.rs`, `shipped-prompts/ORX_SYSTEM_PROMPT.md`, `e2e/tests/learned-gate.spec.ts`.

### Model picker shows usage left per model

Every model row in the model picker (swarm roster, chat composer, everywhere the picker appears) shows "N% left" for the agent that row would pick, and each agent icon's tooltip shows that agent's own figure, so a model with usage remaining is easy to find. It reads the same plan data as the Usage panel. Plan-wide windows apply to every model. Per-model windows, such as Antigravity's "Gemini" and "Claude and GPT" or Claude's "Fable", apply to the models whose names match. The lowest applicable window counts. The figure is coloured once it is low and shows the reset time on hover.

Files: `ui/src/components/settings/Usage.tsx` (`modelWindow`), `ui/src/components/chat/ModelPicker.tsx`, `ui/src/components/chat/ModelList.tsx`.

### Companion chats rejoin the sidebar once their swarm ends

A swarm's companion chat was hidden from Inbox and Working for good, even after the swarm completed or stopped. It is now hidden only while its swarm is running or paused, and the sidebar refreshes when a swarm's status changes.

Files: `crates/chats/src/db/swarm.rs` (`ACTIVE_SWARM`), `crates/chats/src/db/tables.rs`, `crates/chats/src/commands/mod.rs`, `crates/orx/src/commands/up/sidebar.rs`, `ui/src/components/sidebar/Shell.tsx`.

### Queued agent switch no longer waits on the usage limit it escapes

Switching a swarm member off an agent that had hit its usage limit, such as a used-up Codex plan, queued the switch behind that same limit, so it waited for the reset. A queued message that changes the chat's agent, profile or model is no longer held by the old agent's limit.

Files: `crates/chats/src/usage_hold.rs`.

### Antigravity plan usage in percent

The Usage panel shows Google Antigravity's quota windows (5-hour and weekly, per model group) as percentages, read from `agy usage --json`, instead of only dollars spent.

Upstream shipped the same feature in v0.3.0 ([#1521](https://github.com/alphaXiv/OpenResearch/pull/1521)). Since the merge of `86e2724f` the fork uses upstream's code in `crates/agents-antigravity/` and carries no change of its own here.

### SSH runs keep their host awake

`orx-host` starts SSH runs with `--keep-awake`, as local runs already were, so a remote doesn't idle-sleep in the middle of a run.

Files: `crates/supervisor/src/serve/mod.rs`.
