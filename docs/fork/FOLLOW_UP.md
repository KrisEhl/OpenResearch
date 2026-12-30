# Follow-up work

Written 2026-12-28. Ordered by how much each item matters for daily use.

## 1. Do first

| Item | Why | Size |
| --- | --- | --- |
| Fast-forward `main` to `feat/findings-tab` and push | The installed app is built from a branch that exists only on this computer. The fork's own rule is that everything lives on `main`. Check before pushing that no machine or host names are in the diff: the GitHub fork is public | small |
| Set up one standby copy | None is set, so a lost disk still loses everything. `orx standby add ssh:<machine>`; the first copy is about the size of the data folder | small |
| Decide on the stale `store.db.before-fork` | It is a full copy of the store from before migration `9001` and is not updated. Keep it only as long as going back to the official app is an option | small |
| Run the full e2e suite once | Only the specs each change touched were run. `run-log-move.spec.ts` failed once and passed three times; the cause is unknown | medium |

## 2. Known problems

- **A machine marked unreachable stays that way too long.** On 2026-12-28 an ssh machine that
  answered plain ssh in half a second stayed "unreachable" for almost four hours because the next
  retry was that far away. The retry button fixed it at once. The backoff is upstream's
  (`crates/ssh/src/transport/mod.rs`); the queue should ask for a retry when a run is waiting
  on the machine or a run on it is listed as stuck.
- **A machine that needs "Connect" blocks its queue silently.** The waiting reason says so, but
  nothing asks the user. It should raise a notice like the unreachable complaint does.
- **Entries orphaned in "starting" are matched to the wrong run.** When orx comes up and finds an
  entry still starting, it links it to the next run of the same experiment created after it. If
  the agent asked again in the meantime, that run belongs to a later entry. Match on the run's own
  queue entry instead, or hold the entry (`recover_queue` in `crates/runs/src/commands/queue.rs`).
- **This computer has no size until a run uses it,** so it shows as unknown in "Room for runs" and
  is not a candidate for `--any-machine`. Read it at start-up.
- **A machine only gets a row once a run used it.** An ssh machine that is connected but never
  ran anything cannot be given hours or cores in advance.

- **Two tests fail because of the fork** (full suite run on 2026-12-30, after merging upstream `66a48da9`):
  `update.spec.ts` "Apply names a change still being made, then applies once it finishes" never shows the
  "Work is still running" dialog; it failed before the merge too, so a fork change to how a run starts is the
  likely cause. `remote.spec.ts` "a file on its way to a machine whose login is gone comes back at once" ends
  with the remote session `reconnecting` where upstream has `disconnected`; cause not found.
- **Four upgrade tests fail on this Mac on untouched upstream too** (`upgrade.spec.ts`: rented box,
  Kubernetes, Modal, Modal GPU), so they say nothing about the fork here. CI would tell.
- **`swarm-questions.spec.ts` "a dismissed question wakes its asker" fails now and then** when the whole
  suite runs, and passes alone.

## 3. Never tested

Each of these has code and, at most, a test on a local or fake machine.

- Checkpoint copies from a real ssh machine, including the last copy before an hours-end stop.
- Placement from one real ssh machine to another.
- The "Restart on …" button, the quiet notice and the sleep detection.
- A standby copy over ssh from the live home, and "Copy now", "Hand off" and claim in the app.
- A hand-off from the live home, and chats continuing after a real move.
- "Connect to remote" from another computer to a home running the fork.
- `/fresh` during a running turn, `/fresh-now`, and the start-fresh button in the swarm view.
- Dark mode and the desktop window for every new screen.
- The translations of every new text (written by the model, reviewed by nobody).

## 4. Not built

### Compute

- **Memory per run and per machine.** Only cores and GPUs are counted.
- **Hard limits.** Cores are bookkeeping; a run can use more than it asked for.
- **A switch for `queueRuns` in Settings.** It is edited in `settings.json`.
- **Translated waiting reasons.**
- **Queueing for the other backends.** Only `local` and `ssh` runs queue.
- **Hours in the machine's own time zone.**
- **A warning before an hours-end stop,** so a run can save and exit by itself.
- **Automatic placement without the flag.** It would need orx to know what each machine has
  installed.

### Resilience

- **Start fresh by rule.** The server does not track how full a chat's context is. It would need
  each agent adapter to report it.
- **A takeover test:** a scheduled check that a fresh agent can continue from the record alone.
- **Adopting runs the standby copy does not know** after the home is lost.
- **Refusal of an old home by the worker.** Needs a change to `orx-host` and its wire format, and
  so a new worker program on every machine.
- **A hand-off that waits for running turns,** or hands them over.
- **A command to remove the fork's tables,** to go back to the official app without the copy.
- **Encrypted standby copies.** A copy on another machine is as readable as the original.

### Research record

- A reminder at the end of a turn for work that only read literature.
- A cold-reader check: a fresh agent reads the record and reports what it cannot follow.
- An "unclear" button on a finding that asks the agent to rewrite it.
- A figure in the Findings tab.
- Links from "Rests on" to the runs.
- A "read in full" mark on sources.
- A referee role in a swarm that can veto an incoherent record.
- A control in the app for `requireLearnedSince`.

### Agents

- Shorter context for swarm members (measured: a member woken by a post reads a large prompt each
  time).
- The main metric for the Santa project is still the default one.

## 5. Code quality

- `crates/runs/src/commands/queue.rs` is over 1,300 lines and holds the decision, the
  dispatcher, the HTTP commands and the views. Split the decision (`decide`, `fits`) from the
  commands.
- `crates/runs/src/commands/durable.rs` mixes checkpoints, stuck runs, notices, restart and the
  hours-end stop.
- Machines have two sources of truth: upstream's `hosts` (connections) and the fork's `machines`
  (sizes, hours). A machine's row should follow its connection, not its first run.
- The standby and home commands shell out to `rsync` and `ssh` directly (`run_direct`) because
  the connection helper only serves machines connected in the home. One path would be better.
- The home counter lives in the homes only. As long as the worker does not check it, two homes
  that never see each other's marker can both start runs.

## 6. Keeping up with upstream

- Merge, never rebase, so the commit links in FORK_CHANGES.md stay valid.
- Upstream touches the same files often: `crates/runs/src/commands/engine.rs`,
  `ui/src/components/chat/ChatPanel.tsx`, `shipped-prompts/ORX_SYSTEM_PROMPT.md`, the message
  catalogs. Expect conflicts there.
- An upstream store migration with a number above `9000` would collide with the fork's.
- Offer upstream the small, general fixes (companion chats, the queued agent switch, the table
  component) so the fork has less to carry.
