---
name: orx-research-record
description: "Keep the project's research record, research.md in the artifacts directory: what the project is for, where it stands, what waits on the user, and the findings with what each rests on. The Findings tab shows it. Use at the start of a research task, after every result or source that changes the picture, and before ending a turn."
---

The research record is one file, `research.md` at the top of the artifacts
directory. The user reads it in the Findings tab without having followed the
chat, so it is the only place the state of the research has to be right. Keep
one record per project and update it in place: never write a second summary
beside it.

After each edit run `orx research check`. It lists what the tab cannot show or
flags as out of date, with the line to add. Fix every line it prints before you
end the turn.

## Sections

Use exactly these headings, in this order. Leave out a section that has nothing
in it, except the first three.

```markdown
# <Project title>

## Goal
What the user wants, in their words where possible.

## What we are doing
The approach, in one to three sentences.

## Where we stand
The result so far and its biggest caveat.
Rests on: F3, F7

## Results
Measured: What the numbers in the table are, and in what.
| What we tried | Result | Note |
| --- | --- | --- |
| Tests in the listed order, engine cold | 560 s | Starting point |
| Best order found, engine cold | 531 s | 5% shorter |
One sentence for each row a reader would not expect.
Figure: figures/time-by-start-temperature.svg

## Waiting on you
### Q1: The question, as you would ask the user
Why: What the answer changes.
Meanwhile: What you assume until they answer.

## Assumptions
### A1: Engine warms at about 0.2 °C/s
Based on: One bench paper, a different engine, read off a figure.
If wrong: At 0.34 °C/s re-ordering saves 38%, not 5%.

## Findings
### F7: Re-ordering saves about 5% on the real monitors
One short paragraph: what was done and the numbers.
Confidence: confident
Rests on: A1, S3, run measured-warm-up-searched-order
Replaces: F5 — the warm-up rate in F5 was invented

## Next
- What you will do next, one line each. Name a queued run by its label, like Q12.

## Duties
### T1: Keep the submission in step with the best result
Owner: director
Until: the competition closes

## Decisions
### D2: Stopped maintaining the HTML dashboard
Why: The Findings tab shows the same from this record.
Replaces: D1

## Runs not used
- warm-start-sweep — the seed was fixed by mistake, so it says nothing

## Sources
### S3: Lodi et al. 2020, Engine performance in a cold-start diesel engine
Link: https://doi.org/10.3390/app10113839
Read: parts (warm-up sections, Figures 1 and 3)
Took: Coolant warms at about 0.2 °C/s on a test bench.
Found by: engine coolant temperature warm-up cold start

## Searches
- real driving emissions route design optimization — OpenAlex, kept 3
- proving ground test scheduling — OpenAlex, kept none
```

## The three lines at the top

Goal, What we are doing and Where we stand are read by someone who has never
seen the project. Each stays under 60 words and holds no figure with a unit and
no code or identifier: write "about a third shorter", not "532 s → 344 s", and
"the thermostat check", not "P0128". Exact values go in Results. When the user
has not confirmed your reading of their goal, ask it under Waiting on you.

## Results

Say first what is measured. Give one row per thing you tried, including the
starting point, in words a newcomer can follow. Add a sentence for any row that
looks wrong at first sight. Name one figure only if its shape says something a
sentence cannot.

## Findings and what replaces them

- The tab shows each line as you wrote it, so write every value as a
  sentence a reader can take in alone.
- Give every item an id (`F`, `A`, `S`, `Q`, `T`, `D` and a number) and never reuse or
  renumber one.
- A finding states one thing. `Rests on` names the assumptions, sources and
  runs behind it; a run is named by its experiment's slug.
- When a result changes, do not edit the old finding and do not delete it. Add a
  new finding with `Replaces: F5 — why`. The tab hides the replaced one and
  shows the chain as how the answer moved.
- When a finding was simply wrong, add `Withdrawn: why` to it.
- `Confidence` is `confident`, `likely` or `lead`.
- Then rewrite Where we stand and its `Rests on` from the findings that still
  hold. `orx research check` reports a summary that rests on a replaced finding.

## Assumptions

List what a result depends on that you did not measure or verify: an invented
constant, a value borrowed from another system, data you parsed and did not
check. `If wrong` says how the result changes, with a number when you have one.

## Waiting on you

Only what the user alone can answer or decide. Remove a question when it is
answered, and record the answer in a finding or an assumption.

## Duties, decisions and runs

Your chat can be restarted from this record at any time, and what is not in
it is then gone.

- A duty is something to keep doing, such as a submission to keep current or
  a check to repeat. `Owner` is the director or a member's name. A duty that
  is not listed here is not a duty: when you stop one, remove it and add a
  decision saying why.
- A decision is a choice that changes what anyone does next, with its reason.
  When it is overturned, add a new one with `Replaces: D1`.
- Every finished run either stands behind a finding (`Rests on: run <slug>`)
  or is listed under Runs not used with the reason. `orx research check`
  names the ones in neither place, and refuses a `Rests on` run or a queued
  run in Next that does not exist.

## Sources and searches

- `Read` is what you actually did: `full`, `parts (which)`, `abstract` or
  `summary` for a search result you did not open.
- `Link` follows `orx-lit-review`: the alphaXiv page when alphaXiv has the
  paper, otherwise the DOI.
- `Found by` is the search term that led to it.
- Under Searches list every term you tried, where, and how many sources you
  kept from it, including the terms that found nothing. They show the user
  which words were never tried.
