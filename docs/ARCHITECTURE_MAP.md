---
markmap:
  initialExpandLevel: 2
  colorFreezeLevel: 2
---

# OpenResearch fork

## The pieces at run time

- Home (the user's computer)
  - `orx up`: the local server, 127.0.0.1 only, no login
  - Desktop window and web UI talk to it
  - Store: `store.db` (SQLite) in the data folder
  - Settings: `~/.config/openresearch/settings.json`
  - Home marker: `~/.orx/home.json` (counter, name)
- Agents (the user's own tools)
  - Claude Code, Codex, OpenCode, Cursor, Antigravity, ACP agents
  - Started by orx with its system prompt and skills
  - Call back into orx through the `orx` CLI
- Machines that run experiments
  - This computer (`local`)
  - SSH machines (`ssh:<alias>`)
    - Worker folder `~/.orx/engine` (runs, sources, bin)
    - `orx-host`: the worker program orx copies there
  - Other backends: Slurm, Kubernetes, Ray, Modal, HF Jobs, Vercel, OpenResearch boxes
- openresearch.sh
  - Account, published projects, update manifests
  - Nothing goes there unless the user publishes

## Rust crates (`crates/`)

- Entry
  - `orx`: the CLI and `orx up`; wires every command to the server
  - `api`: shared HTTP pieces
- Research work
  - `projects`: projects, experiments, artifacts, worktrees
  - `runs`: runs, the run engine, monitoring
    - `commands/queue.rs`: run queue and dispatcher (fork)
    - `commands/durable.rs`: checkpoints, stuck and quiet runs, restart, hours-end stop (fork)
    - `commands/standby.rs`: standby copies (fork)
    - `commands/home.rs`: home counter, hand-off, claim (fork)
    - `commands/record.rs`: research record checks against the store (fork)
  - `compute`: backends and `orx exp run` arguments
  - `remote`: SSH connections, the ssh helper, file copies
- Chats and agents
  - `chats`: chat sessions, swarm, message queue, handoff, start fresh
  - `turns`: one agent turn: launch, steer, interrupt, permissions
  - `agents`: agent registry
  - `agents-contract`, `agents-shared`: what every agent adapter implements
  - `agents-claude`, `agents-codex`, `agents-opencode`, `agents-cursor`, `agents-antigravity`, `agents-acp`
  - `keep`, `orx-keep`: keep an agent process alive across an app restart
- Worker side
  - `orx-host`, `orx-host-proto`: worker program and its wire format
  - `orx-signals`: reads progress signals from run logs
  - `orx-usage`: cores, memory and GPUs of a machine
  - `host-binary`: embeds the worker program in the app
- Foundations
  - `store`: SQLite store and migrations (fork migrations from 9001)
  - `store-sql`: the only place for raw SQL
  - `system`: settings, paths, clock, git, locks, cost log
  - `user-env`: the user's shell environment
  - `account`: openresearch.sh account, updates, papers

## UI (`ui/src`)

- Project workspace
  - Chat panel (`ChatPanel.tsx`, `chat/`)
  - Tabs: Experiments, Findings (fork), Cost (fork), Artifacts, Code, Skills
  - Runs strip with the waiting list and stuck runs (`run/QueuedRuns.tsx`)
- Swarm view (`swarm/`)
  - Members, compute panel, start fresh button
- Settings (`SettingsPage.tsx`)
  - Compute: machines, "Room for runs" (`machines/RunMachines.tsx`)
  - Standby copies and hand-off (`machines/Standbys.tsx`)
- Shared
  - `components/ui/`: `DataTable` and the other building blocks
  - `api.gen.ts`: types generated from the server's schema
  - `messages/`: 13 language catalogs (Paraglide)

## What agents are given (`shipped-prompts/`)

- `ORX_SYSTEM_PROMPT.md`: rules every agent gets
- `ORX_CLI_SKILL.md`: how to use the `orx` CLI
- Skills
  - `orx-experiment-runs`, `orx-compute`
  - `orx-research-record` (fork)
  - `orx-swarm`, `orx-swarm-director`
  - `orx-lit-review`, `orx-paper`, `orx-reports`, `orx-figures`
  - `orx-git`, `orx-python-env`, `orx-project-admin`, `orx-customize`, `orx-feedback`

## Fork features

- Research record
  - `research.md` in a fixed format
  - Findings tab
  - `orx research check`
  - Launch refusal without a record (`requireResearchRecord`)
- Compute
  - Run queue (`queueRuns`), `orx queue`
  - Cores and GPUs per run (`--cpus`, `--gpus`) and per machine
  - Machine hours, hold switch, stop runs at hours' end
  - `--any-machine`: start on another machine with room
- Resilience
  - `--resumable` and `ORX_CHECKPOINT_DIR`
  - Stuck and quiet run notices
  - Only the user restarts a run
  - Standby copies (`orx standby`)
  - Home hand-off, take-over, claim (`orx home`)
  - Start fresh from the record (`/fresh`)
- Visibility
  - Cost tab: tokens, tool time, retries
  - orx command log (names only)

## How a run flows

- Agent runs `orx exp run`
- Server checks the record and the main metric
- Queue decides: start, wait, hold or place elsewhere
- Run engine launches on the machine
- Worker runs it and writes logs and signals
- Home monitors, copies checkpoints, shows it in the runs strip
- Run ends: the chat is told, the queue moves on

## Tests and tools

- `e2e/`: Playwright specs, the only tests
- `scripts/dev.ts`: dev server per worktree
- `scripts/build-macos-app.sh`, `scripts/build-host.mjs`
- `scripts/install-fork-remote.mjs`: fork orx on a Linux machine

## Documents

- `AGENTS.md`: rules for working in the repo
- `FORK_CHANGES.md`: every fork change with its commit
- `COMPUTE_AND_RESILIENCE_DESIGN.md`: queue, standby and home design
- `RESEARCH_VIEW_REQUIREMENTS.md`: Findings tab requirements
