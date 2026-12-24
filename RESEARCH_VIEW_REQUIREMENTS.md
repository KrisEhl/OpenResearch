# Research view: what orx needs

Tracks what orx has to gain before the research view can be generated from real data instead of the sample.
The sample is the artifact "Research dashboard" (`https://claude.ai/artifact/JJnofcKGLSJzwCqVPFSraP`).
Update this file whenever the sample gains or loses an element.

Checked against the code on 2026-12-19, base `ba4bf94e` plus the fork commits in `FORK_CHANGES.md`.
Rows marked ✔ were re-read by hand after the first pass; the others come from one read of the code and should be re-checked before building on them.

"Dashboard" already means the whole web UI in `arc/dashboard.md`, so this feature is called the **research view** here.

## Status key

| Mark | Meaning |
| --- | --- |
| Ready | orx stores it and an API returns it. Only UI work. |
| Derive | orx stores the pieces. Needs a query, a route or a small field. |
| New | Nothing is stored today. Needs new storage and a way for agents or orx to write it. |

## 1. Runs, chart and compute

| Element in the sample | Today in orx | Status | Change needed |
| --- | --- | --- | --- |
| Run list per project: status, commit, start, end, exit code | `runs` table; `GET /api/projects/{id}/runs` returns `ApiRun[]` (`crates/runs/src/commands/mod.rs:769`, `crates/runs/src/run.rs:354`) | Ready | None |
| Live updates | `/api/events` sends `RunUpdated`, `RunMonitor`, `HostUpdated` (`arc/dashboard.md:46-56`) | Ready | None |
| Hypothesis and why per run | `local_experiments.title` and `description`; tree through `parent_experiment_id` ✔ | Ready | None for the text. See §3 for the link to a question |
| Metric value per run, live while running | A run prints `::orx:: {"step":..,"m":{..}}` lines ✔ (`agent-skills/orx-experiment-runs/SKILL.md:54`). The monitor summary carries a live `headline{name,label,value}` (`crates/runs/src/monitor.rs:1280-1341`). Trackio is optional | Ready | None, if the run reports signals. A run that prints nothing has no value until an agent records one |
| Direction: lower or higher is better | Per experiment only: `<signal better="lower\|higher">` in the experiment's view ✔ (`references/view.md:25`), inherited from the parent | Derive | A project-level primary metric: name, direction. One field on the project, or taken from the root experiment's view |
| "Best so far" line and baseline | Not stored. Comparison exists only against the parent run (`monitor.rs:470`) | Derive | Compute in the route from kept runs in time order. Baseline = root experiment's run |
| Verdict: kept, dropped, unclear | Not stored. `result_markdown` is only the engine's failure or cancel reason, not a result (`crates/runs/src/reconcile.rs:490`) | New | Verdict per run, written by the agent or Referee (§3) |
| Iterations on the x-axis | `orx milestone` notes are per chat, only the newest 20 are kept ✔ (`crates/chats/src/db/report.rs:8`), and they are deleted when the report is turned off | New | Iterations as project-level entries (§3). Milestone notes cannot serve as they are |
| Ran on: machine | `host` for ssh and slurm runs only (`crates/compute/src/handle.rs:168`). `None` for local, modal, hf, openresearch | Derive | Show the backend kind where `host` is empty; name the local machine |
| Ran on: hardware | Requested flavor for modal, hf, openresearch, slurm (`gres`, cpus, mem). Nothing for ssh or local runs. `hosts` table has no hardware columns ✔ | New for ssh | `orx-host` reports CPU, memory and GPU models once per connection; store on `hosts` |
| Time per run and per machine | `started_at`, `ended_at` on `runs` | Ready | Sum in the route |
| Cost per run | `price_json` (rate) and `billed_json` (bill) on `runs` ✔. Priced only for hf, modal, openresearch. `run_cost` is private ✔ (`crates/runs/src/spend.rs:140`) | Derive | Add cost to `ApiRun`, or a per-project spend route. Own machines stay "no charge" |
| Machine load | `GET /api/compute/gpus` runs `nvidia-smi` on demand for hosts with live runs ✔ (`crates/compute/src/commands/gpus.rs:96`). CPU and memory only for the local machine (`system_metrics.rs`) | Derive for GPU, New for CPU | Not in the sample yet. Optional |

## 2. Needs you

| Element in the sample | Today in orx | Status | Change needed |
| --- | --- | --- | --- |
| Agent question: title, body, options, asker | `swarm_questions` ✔ (`0001_store/up.sql:555`); `swarm_ask` tool | Ready | None |
| Director answered it itself | `answered_by="director"`, `answer_text`, `answered_at` ✔ | Ready | None |
| Your answer | `POST /api/swarms/{id}/questions/{qid}/answer` (`crates/chats/src/commands/swarm.rs:419`) | Ready | None |
| One list across all projects, grouped by project | Questions come only inside `GET /api/swarms/{id}`. Per swarm there is only a count | Derive | A route listing open operator items over every project's swarms, with the project id on each |
| Project list: headline, items needing you, runs going | Projects and runs are listed per project; no headline exists (§3) | Derive, after §3 | One route, or computed in the UI from the per-project ones |
| "The director answered N others itself" | `answered_by="director"` rows ✔ | Ready | None |
| "If you don't answer": the default | `fallback_action` ✔: what the asker keeps doing while waiting. It is not applied as an answer | Derive | Reword in the UI as "meanwhile", or add a real default answer |
| Deadline: "default in 20 min" | No deadline, timeout or auto-answer anywhere ✔ (no match for `deadline`, `expires_at`, `auto_answer` in the swarm code) | New | Optional `deadline` and `default` on `swarm_ask`; a sweep that applies the default and records it as a decision. `swarm_ask`'s schema only grows (`arc/storage.md:29`) |
| "Pauses work" | Questions never block (`swarm.rs:961`, `:4092`) | New | Comes only with the Referee's challenge (§4) |
| Questions outside swarms | Single-chat questions live in message parts, not `swarm_questions` | Derive | Include them in the project list, or leave the list swarm-only in the first version |
| Discuss with the agent | Chat route exists: `/projects/{p}/tasks/{session}`. Asker's chat: `swarm_members.session_id`; director: `swarms.companion_session_id`. Drafts are an in-memory map, and nothing can set one from navigation ✔ (`ui/src/composerStash.ts:375`) | Derive | A way to open a chat with a draft set. In-app only: no new link format needed |
| Same link from outside the app | `openresearch://` handles only `reproduce/…` and `p/…` (`src/commands/app.rs:529`) | New | A new `openresearch://chat/…` form. Only needed if the view is ever shown outside the app |

## 3. The research record

None of this is stored today. It is the core new piece: one append-only, project-level record.

| Element in the sample | Today in orx | Change needed |
| --- | --- | --- |
| Findings with a grade and what backs them | Prose in board posts and status reports | Finding entry: claim, cited runs and sources, grade. Refused if a citation does not resolve |
| Question each experiment serves | Not recorded | `--serves` on `orx create-experiment`, or a link written by the Referee |
| "Learned" per experiment or iteration | Free text appended to the description by convention; no code reads it ✔ | Result entry with a verdict and one learned line |
| Sources and how each was read | `orx paper` prints and stores nothing ✔ (`src/commands/paper.rs:44-49`). Nothing for web pages | Source entry written by `orx paper` itself (overview or full, which chat). A declared entry for reads orx cannot see |
| Decisions with reasons | Scattered: steers in `swarm_posts` (`meta.kind="steer"`), `runs.cancel_reason`, question answers. No per-project list | Decision entries written from those existing events, plus a project route |
| Iterations | See §1 | Iteration entries opened and closed by `orx milestone` |
| Headline and summary | Per-chat status report, free Markdown, first sentence is a headline by convention (`crates/chats/src/report.rs:55`). No project-level one | One headline per project, changed only with the user's approval |
| Deliverables with versions and what they rest on | Artifacts are a folder scan, no registry, no versions, no link to a run or commit (`crates/projects/src/artifacts.rs`, `arc/storage.md:43`) | Deliverable entry: path, version per write, findings it rests on, sign-off |
| Open issues strip: one chip per issue, full view on click | Nothing | Issue entry written by the Referee: title, short label, what happened, why it matters, role of each item involved, fix with its cost, what happens if left alone |
| Coverage figures (in the Referee's view) | Nothing | Computed from the record. No storage of its own |

Writing surface: an `orx record …` CLI family, following `orx milestone` as the template (`src/main.rs:145`, `:994`, `:1662`; `src/commands/milestone.rs`). Agents learn of it through `SYSTEM_PROMPT.md`, `SKILL.md` and the skills `orx-results`, `orx-lit-review`, `orx-paper`, `orx-reports`, `orx-swarm-director`.

Storage: new tables in a migration `0007_…` owned by `crates/chats` (migrations may reshape the store: `arc/storage.md:31`).

## 4. The Referee

| Element in the sample | Today in orx | Change needed |
| --- | --- | --- |
| A Referee agent per swarm | Tool roles are Member, Companion (the director), Observer, None (`crates/chats/src/commands/tools.rs:20-63`) | A new role with its own chat, prompt and cadence beside the director's check-ins |
| Challenge with the five-part brief | Nothing | Challenge entry: question, short label, what we're doing, claim, objection, what is paused, and the "uphold" option with its consequence, all written by the Referee. The director adds its view and the "override" option with its consequence. orx adds the evidence cards, history and status |
| A hold that refuses launches | Every swarm launch passes `admit_swarm_run` (`crates/chats/src/swarm.rs:1402`, called from `src/commands/up/api_v2.rs:120`) | A check beside it that refuses a launch matching an active hold, with a message naming the challenge |
| Director must revise or override | Director triage exists for questions only | New director tool, or `orx record` verbs, for revise and override with a reason |
| Escalation to you | The operator queue exists for questions | Reuse it: an overridden high-severity challenge becomes an operator item |
| Headline proposal | Nothing | A proposal entry that only the user can approve |

## Writing guidance for challenges and issues

The Referee and the director write the parts of a challenge or issue that need judgment (§4). The record can check that every field is filled and that every id and number exists. It cannot check that a person can follow the text. This guidance covers that part.

Where it goes, so the model meets it at the moment of writing:

- The Referee's skill, as the standing explanation.
- The `--help` text of `orx record challenge` and `orx record issue`, one line per field.
- The refusal message when a field is missing or too terse, naming the field and what it is for.

Draft, to be tested against real challenges before it is relied on:

```text
You are writing for the person who owns this project. They read this on a
dashboard between other work. They have not followed the swarm's chat, do not
remember what F2 or R13 are, and will decide from your text alone. If they
misunderstand it they will make the wrong call, so plain beats precise-but-dense.

Write each field as you would explain it to a colleague from another team:

- question: the decision as one yes/no question in everyday words.
  "Give up on crossover for large programs (150–199)?" not "F2 scope dispute".
- doing: what was tried and what came out, in two or three sentences. Say what
  a method is the first time you name it ("crossover, combining parts of
  near-miss solutions").
- claim: the claim under dispute, restated without ids.
- objection (Referee) / view (director): your own side only, with the one fact
  it rests on. Do not describe the other side's position.
- paused: what stops, and that everything else continues.
- option + consequence: a two- or three-word label, then what will actually
  happen to the record and to the swarm's time if the person picks it.
- short label: under five words, for a chip.

Ids such as F2 or R13 are links for the reader to follow, not the explanation.
Every sentence should still make sense with the ids removed. Give numbers with
what they mean: "3 points better, when repeat runs vary by about 20" rather
than "within noise". State what you don't know as plainly as what you do.
```

For an issue, the fields are: title, short label, what happened, why it matters, the role of each item involved, the fix with its cost, and what happens if it is left alone. The same guidance applies.

## 5. The view itself

| Piece | Today in orx | Change needed |
| --- | --- | --- |
| A place in the UI | Project views are right-panel tabs: `experiments`, `files`, `artifacts`, `terminal` (`ui/src/workspaceState.ts:2`, `ui/src/App.tsx:1833`, `ui/src/components/WorkspaceTools.tsx:58`) | A new tab kind, or a full-width route like `projects.$projectId.skills.tsx`. The sample needs width, so a route fits better |
| Nearest existing view | The Progress tab: `ExperimentsClimb.tsx`, `ExperimentsTable.tsx`; per-chat `StatusReport.tsx` | Reuse their run and chart pieces where they fit |
| Data route | None | One project route returning the record, or several small ones. The API only grows once shipped (`arc/remote.md:52`) |
| Text | — | Every string through Paraglide in every catalog |
| Egress | — | If any record content is sent to a model (the Referee reads it), add it to the list in `arc/storage.md:89-114` and to `e2e/src/outside.ts` |

## Choices that are costly to undo

Get a yes on each before building (AGENTS.md, "Raise the expensive choice first").

1. The stored shape of the record: entry kinds, ids like `F12`, append-only.
2. `orx record …` as the writing surface, and its verbs.
3. New optional fields on `swarm_ask` (`deadline`, `default`): the schema only grows.
4. Any new `/api` route and its response shape.
5. The Referee as a new role, and the hold rules.
6. A project-level primary metric and where it is stored.
7. An `openresearch://chat/…` link form, only if the view must work outside the app.

## Suggested order

1. **View over what exists.** Runs, chart, compute and the project-wide question list. Needs only the Derive rows in §1 and §2. Useful on its own.
2. **The record.** Storage, `orx record`, automatic capture from `orx paper`, run finish, steers, cancels and answers.
3. **The Referee and holds.**
4. **Deadlines and defaults on questions.**

## Corrections to earlier assumptions

- `orx paper` does not record what was read. It only prints.
- Milestones are per chat and capped at 20 notes, so they are not an iteration history.
- `result_markdown` is not a result written by an agent.
- Live metrics do not need Trackio; `::orx::` signal lines are enough.
- `fallback` on a question is what the agent does meanwhile, not a default answer.

## Design pass of 2026-12-21: overlaps found with what orx already does

The view is now a **Findings tab in the right-hand panel**, not a separate dashboard. Mock: https://claude.ai/artifact/4BosoyVzEwP4JPAWzLchz2. Sections 1, 2 and 5 above describe the earlier standalone board; where they disagree with this section, this section holds.

Overlaps not accounted for above (read in `agent-skills/`, 2026-12-21):

- **An experiment node already carries its question and what was learned.** `orx exp desc` holds "why the node exists, the question or hypothesis it tests" and, once a run answers it, a `Learned: …` line (`agent-skills/orx-experiment-tree/references/notes.md`). It is free text in one field.
- **orx already says "round"** for a set of children tried under the current best (`orx-experiment-tree`). The sample's "iteration" is the same idea. Use "round".
- **The sample's "run" (R7) is orx's experiment node.** In orx a run is one execution of a node, and a node can have several. Use orx's words.
- **Direction reviews already exist.** After a few results the agent chooses refine, pivot, raise the bar or stop, and records it with `orx milestone "<move: why>"` (`references/review.md`). These are the sample's decisions. Limits: per chat, 20 kept, no UI shows them.
- **A per-run reviewer already exists in swarms** (`assign_reviewers`, `pick_reviewer` in `crates/chats/src/swarm.rs`). The Referee extends this from one run to the whole story.
- **`orx-lit-review` has a citation contract.** Not yet compared with the "source read in full / abstract only" field.

Consequences:

- A first Findings tab needs **no new storage and no new command**: experiments with their question, `Learned:` line, status and lineage, plus milestones as the moves between rounds.
- First-class findings (one claim citing several experiments and papers, with a grade) remain new.
- The single-chat research loop has no director and no Referee. The tab must work there too, with the agent's own direction review as the check.
- A fork-only store migration will collide with upstream's next numbered migration (currently 0001–0006). Decide before adding a table.

Settled with the user on 2026-12-21:

- Use orx's words: experiment, run, round. No "iteration".
- Rounds follow the experiment tree, not a straight line.
- The sidebar badge counts only what awaits the user's answer.
- The tab works for a single chat without a swarm.

Checked on 2026-12-21:

- **Citation contract.** `orx-lit-review` already requires "Read a paper before using it as claim-level support". It is a rule in the instructions; nothing stores whether it was followed. The "abstract only" marker is the stored form of that rule, so the two agree.
- **Fork migration number.** Diesel applies every migration the file lacks, in version order, whatever was applied before (`diesel_migrations` 2.4.0, `pending_migrations`). A fork migration numbered far above upstream's (for example `0101_…`) therefore does not collide with upstream's next ones. Two conditions: it must only create its own tables, never alter upstream's; and a build without it refuses to open the store ("written by a newer orx", `crates/store/src/open.rs`), so the official app can no longer open this database. New tables also need their own `print_schema` section in `crates/store/diesel.toml`.
- **Referee without code.** The director's playbook is one included file (`crates/chats/src/playbook.rs`), and members read `orx-swarm`. A first Referee can be an ordinary swarm member briefed by a new skill file, raising challenges through the existing operator questions and posting loose ends on the board. That needs no Rust change. It cannot enforce a pause or feed a structured issue list; those need code.

Measured on the user's own data on 2026-12-21 (read through the running server's `/api`; project "agent bloat", swarm "Santa 2026: close the shared-core gap"):

- 184 experiments, all 184 with a description. The question or reason is reliably there.
- 157 experiments have runs. Only 11 descriptions contain a `Learned` line (7%).
- 1,011 board posts: 733 untagged member posts, 77 run-finished cards (1 with a summary, and that one is an error text), 10 posts tagged `breakthrough`, 8 `blocker`.
- So results are written as free-text board posts, not into the experiment. A tab built only on `Learned` lines would be nearly empty for this project.
- Not checked: milestones (the recorded moves between rounds).

Built on 2026-12-21, branch `feat/learned-gate`, uncommitted:

- **Launch check.** With `requireLearnedSince` (a time in ms) set in `settings.json`, `orx exp run` refuses a chat that has an experiment created since then whose latest run is `done` and whose description has no `Learned:` line of at least 20 letters or digits. The experiment being launched is exempt, so a re-run works. Failed and cancelled runs need no line. A launch with no chat is not checked. Code: `crates/runs/src/learned.rs`, called from `CreateRun` in `crates/runs/src/commands/engine.rs`.
- Off unless the setting is present. There is no control for it in the app yet.
- Not built: a required description on `orx create-experiment`. Many existing tests create experiments without one, and the user's data shows agents write it anyway (184 of 184).
- Instructions: one line in the swarm member brief (`crates/chats/src/swarm.rs`) and a paragraph in `agent-skills/orx-experiment-tree/references/notes.md`.
- Spec `e2e/tests/learned-gate.spec.ts` is written and typechecks but has not run: Playwright's browser is not installed on this machine.

## Paper links (2026-12-21)

- Every paper link in the overview and in the sources table goes to the paper's alphaXiv version when one exists, at the cited page when it is known. orx already tells agents this in `agent-skills/orx-lit-review/references/citations.md`; the view must follow the same rule and never show an arXiv or publisher link for a paper that alphaXiv has.
- A source without an alphaXiv version keeps its DOI link and is marked as such in the sources table, so it is visible which papers cannot be opened in the app's reader.
- In the car sensors project, 1 of 16 sources links to alphaXiv and 14 link to a DOI. Whether any of the 14 has an alphaXiv version was not checked.

## Findings tab, first iteration (2026-12-21)

Built on branch `feat/findings-tab`.

**The record.** One file per project, `research.md` at the top of the artifacts
directory, in a fixed format the agent keeps: Goal, What we are doing, Where we
stand (with `Rests on: F…`), Results (what is measured, one table), Waiting on
you (`Q…`), Assumptions (`A…`, based on, if wrong), Findings (`F…`, rests on,
replaces or withdrawn), Next, Sources (`S…`, link, how far it was read, what was
taken, the search term that found it) and Searches (every term tried). The
format and its rules are the `orx-research-record` skill; `SYSTEM_PROMPT.md`
points agents to it.

**The check.** `crates/projects/src/research.rs` parses the record and lists
problems: a missing or overlong summary line, a figure with a unit or a code in
the summary, a results block without "Measured" or a table, a finding without
`Rests on`, a reference to an id that does not exist, a replacement without a
reason, a source without a reading depth, and a summary that rests on a finding
that was replaced or withdrawn. `orx research check` prints them for the agent
and exits 1; the tab shows them under "Missing or out of date".

**The tab.** Findings sits beside Progress, Artifacts, Files and Terminal
(Cmd/Ctrl+Shift+D). It shows the three summary lines, the numbers one click
down, what waits on the user in red, the assumptions as a table, then findings,
how the answer moved, next steps and sources grouped by reading depth. It
refreshes when the file changes.

**Decided on the way.** The tab's open state is kept in the browser's local
storage, not in the saved window state: the API guard refuses a new tab kind in
saved state because builds that are already out could not read it.

**Not built yet.**

- Refusing a launch while the record has problems (today only the tab and the
  command report them).
- The cold-reader test: a second agent that reads only the summary and results
  and has to say back what they mean.
- An "unclear" button on a block, and answering a question from the tab.
- Numbers checked against the recorded runs; `run …` in `Rests on` is shown as
  text and does not link to the run.
- The agent-nominated figure (`Figure:` is parsed and not shown).
- "Read in full" on a source, and a log of what `orx paper` actually opened.

## Since the first iteration (2026-12-21)

- **Answering from the tab.** Each "Waiting on you" question has an answer form; the answer is sent to the open chat as a message that tells the agent to record it.
- **Launch refusal.** With `requireResearchRecord: true` in settings, a chat cannot launch a run while the project's `research.md` is missing or has problems. The refusal lists the problems and names `orx research check`.
- **Sources are always shown**, with an explicit line when the record lists none.
- **Tables** in the tab use the shared `DataTable`.

## Cost tab (2026-12-21)

A per-project tab (Cmd+Shift+K) built only from what orx already stores; agents supply nothing and nothing leaves the machine. `GET /api/projects/{id}/cost?days=N` reads the project's turns, their token samples and the tool calls in their messages, and returns: a total; turns, failures, retries, time and tokens by who started the turn, by chat and by model; the turns that touched the research record, wrote a status note or hit a launch refusal; tool calls with `orx` commands named separately; and the latest 60 failed turns and tool calls with their error text. Like Findings, the tab's open state is kept in localStorage.

Recorded since 2026-12-21 (nothing from agents, nothing leaves the machine):

- **Every `orx` command run from a chat**: command name (no arguments, they can hold secrets), duration, outcome and error text. The CLI appends a line to `<data dir>/cost-log/YYYY-MM.jsonl` after the command returns.
- **Every retry of a turn**, with who retried and the reason, in the same file. The store drops the reason once the turn recovers.
- **Start and end of each tool call**, as `startedAt` and `endedAt` on the tool part in the chat message, stamped when orx saves the message (so accurate to the save interval, not to the millisecond).

The log is a file and not a store table on purpose: a store with a migration another build does not know is refused by that build, which would lock the official app and our backup builds out of the data.

Not built: tokens per tool call (the agents do not report them), run queue and run time, and trimming old log files.
