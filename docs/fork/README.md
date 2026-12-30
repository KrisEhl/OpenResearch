# Fork documentation

What this fork adds to OpenResearch, how to use it, and what is left to do. Written 2026-12-28.

| Document | What it holds |
| --- | --- |
| [FEATURES.md](FEATURES.md) | Every fork feature: what it does, how to use it, its settings, where the code is, its limits and its tests |
| [FOLLOW_UP.md](FOLLOW_UP.md) | Known problems, what was never tested, what is not built, and ideas, in order of importance |
| [../ARCHITECTURE_MAP.md](../ARCHITECTURE_MAP.md) | The architecture as an outline a mindmap plugin renders |
| [../../FORK_CHANGES.md](../../FORK_CHANGES.md) | The change log: one row per change with its commit, and the rules for working on the fork |
| [../../COMPUTE_AND_RESILIENCE_DESIGN.md](../../COMPUTE_AND_RESILIENCE_DESIGN.md) | The design behind the queue, checkpoints, standby copies and the home move |
| [../../RESEARCH_VIEW_REQUIREMENTS.md](../../RESEARCH_VIEW_REQUIREMENTS.md) | The design behind the research record and the Findings tab |

## State on 2026-12-28

- **Base:** upstream `main` at `66a48da9` (v0.3.0), merged on 2026-12-30.
- **Branch:** the work since 2026-12-21 is on `feat/findings-tab`. `main` and the GitHub fork are
  still at `e9e82464`, so none of it is pushed. FORK_CHANGES.md says everything lives on `main`;
  that holds again once `main` is fast-forwarded.
- **Installed app:** `/Applications/OpenResearch.app` is built from `d4a86980`, with auto-update
  off. Earlier builds are kept in a backup folder outside the repo.
- **Store:** the fork migrations `9001` and `9002` have run on the live store. A build without
  them, the official app included, refuses to open it. The store as it was before `9001` is
  `store.db.before-fork` in the data folder.

## Settings the fork reads

All in `~/.config/openresearch/settings.json`. Absent means off.

| Key | Effect | In use here |
| --- | --- | --- |
| `queueRuns` | A run that cannot start waits in the queue instead of being refused | on |
| `requireResearchRecord` | A chat cannot launch a run while `research.md` is missing or has problems | on |
| `requireLearnedSince` | A chat cannot launch a run while an earlier experiment of its own lacks a `Learned:` line (value: a time in milliseconds) | off |
| `autoUpdate` | Must stay `false`, or an upstream build replaces the fork | off |

Per project: `mainMetric`, picked from the menu on the Progress chart's title.

Per machine (Settings, Compute, "Room for runs"): cores and GPUs orx may use, hours, the start
switch, and "Stop runs at the end".

## Commands the fork adds

| Command | Who may run it | What it does |
| --- | --- | --- |
| `orx exp run --cpus <n> --gpus <n>` | agents | States what the run needs |
| `orx exp run --after <run> / --after-ok <run> / --priority <low\|normal\|high>` | agents | Order in the queue |
| `orx exp run --resumable` | agents | The run continues from `ORX_CHECKPOINT_DIR` when started again |
| `orx exp run --any-machine` | agents | The run may start on another machine with room |
| `orx queue list / cancel / hold / release / first / priority` | agents and user | Show and change the queue |
| `orx queue restart <Q>` | user only | Start a stuck or stopped run again |
| `orx research check` | agents and user | List the problems in `research.md` |
| `orx standby list / add / remove / copy` | user only for changes | Standby copies |
| `orx home status / hand-off / claim / take-over` | user only | Which computer is the home |
| `/fresh`, `/fresh-now` in a chat | user | Start the chat's agent fresh from the record |

## Building and installing

See "Running the fork" in [FORK_CHANGES.md](../../FORK_CHANGES.md). For a Linux machine that
should be able to take over as home: `node scripts/install-fork-remote.mjs <ssh machine>`.
