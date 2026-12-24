# Fork changes

What this fork ([KrisEhl/OpenResearch](https://github.com/KrisEhl/OpenResearch)) changes on top of upstream [alphaXiv/OpenResearch](https://github.com/alphaXiv/OpenResearch), newest first. Each entry links the commit that carries it. All of it lives on `main`, which is what the installed app is built from.

Base: upstream `main` at [`86e2724f`](https://github.com/alphaXiv/OpenResearch/commit/86e2724f) (2026-12-24, v0.3.0).

## Running the fork

`/Applications/OpenResearch.app` is built from this checkout, with auto-update off so upstream canaries don't replace it.

```sh
node scripts/build-host.mjs                 # all four orx-host targets; Linux remotes need them
pnpm -C ui build
ORX_EMBED_HOST_DIR=target/host-binaries bash scripts/build-macos-app.sh
```

To swap the new bundle in without stopping agents, move `dist/OpenResearch.app` over the installed app, `kill -USR2` the `up --app-window` server, wait for it to exit, SIGTERM its window process, and `open` the app. The new server must start within 5 minutes to adopt the agents the keepers hold.

## Working on this fork

- **Everything lives on `main`,** which is also what the installed app is built from. Branch for a change, then fast-forward `main`.
- **Take upstream by merging, not rebasing,** so the commit links in this file stay valid. After a merge, update the "Base" line above.
- **Every fork change gets a row and a section below,** in a `chore:` commit after the change's own commit, which it links.
- **Never use "Update now" in Settings and never turn auto-update back on.** Either installs an upstream build over the fork.
- **A fork store migration takes a number far above upstream's** (101 and up) and only creates its own tables. Diesel applies every migration the file lacks, whatever was applied before, so upstream's next ones still run. Once a fork migration has run, a build without it refuses to open the store, so the official app can no longer use this database.
- **A change in what agents see or are refused goes behind a setting that is off by default.** The e2e suite and upstream's behaviour stay as they are, and the setting is the off switch.
- **Every table in a tab is built on the shared table,** `ui/src/components/ui/DataTable.tsx`. `DataTable` takes a `name`, the columns and the rows, and gives click-to-sort headers and resizable columns, both remembered per `name`. A column sorts when it has a `sort` function returning the value to order by. A table that needs its own body (virtual rows, live rows) calls `useDataTable` for the header, the sorted rows and the column widths and renders its rows itself, as `run/blocks/Table.tsx` does. Never write a `<table>` with its own header, sort or resize handle; a table too small to need them (two-row strips) says so in its change.
- **Before swapping a new build in,** move the installed app to a backup folder outside the repo, so the previous build can be put back.
- **To try a command as an agent would without the app:** `node dev.ts`, then run `target/debug/orx` with `ORX_DATA_DIR`, `XDG_CONFIG_HOME` and `ORX_CACHE_DIR` pointing into `.dev/` as `dev.ts` sets them, and `ORX_CHAT_SESSION_ID` set to a chat created through `POST /api/chat/sessions`.
- **The e2e suite needs Playwright's browser once:** `pnpm --dir e2e exec playwright install chromium-headless-shell`.
- **Design notes for the research view** are in [RESEARCH_VIEW_REQUIREMENTS.md](RESEARCH_VIEW_REQUIREMENTS.md): what orx stores today, what the view needs, and what was decided.

## Changes

| Date | Change | Commit |
| --- | --- | --- |
| 2026-12-21 | A project can name its main metric | [`586a3d16`](https://github.com/KrisEhl/OpenResearch/commit/586a3d16) |
| 2026-12-21 | Progress tab lists every experiment | [`539cc127`](https://github.com/KrisEhl/OpenResearch/commit/539cc127) |
| 2026-12-21 | Side panel hides, Settings closes | [`1382d8ab`](https://github.com/KrisEhl/OpenResearch/commit/1382d8ab) |
| 2026-12-21 | A run can require a Learned line on earlier experiments | [`a44516c0`](https://github.com/KrisEhl/OpenResearch/commit/a44516c0) |
| 2026-12-19 | Model picker shows usage left per model | [`98eea9f8`](https://github.com/KrisEhl/OpenResearch/commit/98eea9f8) |
| 2026-12-19 | Companion chats rejoin the sidebar once their swarm ends | [`75ffe202`](https://github.com/KrisEhl/OpenResearch/commit/75ffe202) |
| 2026-12-19 | Queued agent switch no longer waits on the usage limit it escapes | [`161a1533`](https://github.com/KrisEhl/OpenResearch/commit/161a1533) |
| 2026-12-19 | Antigravity plan usage in percent | [`7d2626fa`](https://github.com/KrisEhl/OpenResearch/commit/7d2626fa) |
| 2026-12-19 | SSH runs keep their host awake | [`5129d64e`](https://github.com/KrisEhl/OpenResearch/commit/5129d64e) |

### A project can name its main metric

The Progress chart drew whichever headline most experiments shared. A menu on the chart title now picks the project's main metric from the headlines its runs report; it is saved as `mainMetric` in the project's settings. The chart and list then use it, and `orx exp run` refuses an experiment whose view does not lead with that signal, naming the lines to add. Off until a metric is picked. A child experiment inherits its parent's view.

Files: `crates/runs/src/main_metric.rs`, `crates/runs/src/commands/engine.rs`, `crates/projects/src/db/projects.rs`, `crates/projects/src/routes/settings.rs`, `ui/src/components/MainMetricMenu.tsx`, `ui/src/components/ExperimentsClimb.tsx`, `ui/src/App.tsx`, `shipped-prompts/skills/orx-experiment-runs/references/view.md`, `e2e/tests/progress-chart.spec.ts`.

### Progress tab lists every experiment

The list under the chart is one table, newest first, with a Status column in place of the Improvements and No result tabs. A handle resizes the list against the chart, column edges resize the columns, and a long metric label is shortened in the header with the full text on hover.

Files: `ui/src/components/ExperimentsClimb.tsx`, `e2e/tests/progress-chart.spec.ts`.

### Side panel hides, Settings closes

The side panel's button says "Hide panel" and a "Show panel" button brings the last tab back; closing a tab selects its neighbour. Settings has a close button and leaves on Escape. The usage popovers are wider.

Files: `ui/src/App.tsx`, `ui/src/components/WorkspaceTools.tsx`, `ui/src/components/SettingsPage.tsx`, `ui/src/components/ChatPanel.tsx`, `ui/src/components/UsageMenu.tsx`, `ui/src/components/StatusStrip.tsx`.

### A run can require a Learned line on earlier experiments

Agents wrote down why they ran an experiment but rarely what it taught. With `requireLearnedSince` (a time in milliseconds) in `settings.json`, `orx exp run` refuses a chat that has an experiment created since then whose latest run finished and whose description has no `Learned:` line, and names the experiments to fix. Off unless the setting is present; there is no control for it in the app.

Files: `crates/runs/src/learned.rs`, `crates/runs/src/commands/engine.rs`, `crates/runs/src/db/experiments.rs`, `crates/system/src/settings.rs`, `crates/chats/src/swarm.rs`, `shipped-prompts/ORX_SYSTEM_PROMPT.md`, `e2e/tests/learned-gate.spec.ts`.

### Model picker shows usage left per model

Every model row in the model picker (swarm roster, chat composer, everywhere the picker appears) shows "N% left" for the agent that row would pick, and each agent icon's tooltip shows that agent's own figure, so a model with usage remaining is easy to find. It reads the same plan data as the Usage panel. Plan-wide windows apply to every model. Per-model windows, such as Antigravity's "Gemini" and "Claude and GPT" or Claude's "Fable", apply to the models whose names match. The lowest applicable window counts. The figure is coloured once it is low and shows the reset time on hover.

Files: `ui/src/components/Usage.tsx` (`modelWindow`), `ui/src/components/ModelPicker.tsx`, `ui/src/components/ModelList.tsx`.

### Companion chats rejoin the sidebar once their swarm ends

A swarm's companion chat was hidden from Inbox and Working for good, even after the swarm completed or stopped. It is now hidden only while its swarm is running or paused, and the sidebar refreshes when a swarm's status changes.

Files: `crates/chats/src/db/swarm.rs` (`ACTIVE_SWARM`), `crates/chats/src/db/tables.rs`, `crates/chats/src/commands/mod.rs`, `crates/orx/src/commands/up/sidebar.rs`, `ui/src/components/Shell.tsx`.

### Queued agent switch no longer waits on the usage limit it escapes

Switching a swarm member off an agent that had hit its usage limit, such as a used-up Codex plan, queued the switch behind that same limit, so it waited for the reset. A queued message that changes the chat's agent, profile or model is no longer held by the old agent's limit.

Files: `crates/chats/src/usage_hold.rs`.

### Antigravity plan usage in percent

The Usage panel shows Google Antigravity's quota windows (5-hour and weekly, per model group) as percentages, read from `agy usage --json`, instead of only dollars spent.

Upstream shipped the same feature in v0.3.0 ([#1521](https://github.com/alphaXiv/OpenResearch/pull/1521)). Since the merge of `86e2724f` the fork uses upstream's code in `crates/agents-antigravity/` and carries no change of its own here.

### SSH runs keep their host awake

`orx-host` starts SSH runs with `--keep-awake`, as local runs already were, so a remote doesn't idle-sleep in the middle of a run.

Files: `crates/orx-host/src/server.rs`.
