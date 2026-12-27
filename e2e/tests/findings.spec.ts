import { readFileSync, writeFileSync } from 'node:fs'
import { readFile } from 'node:fs/promises'
import path from 'node:path'
import { expect, send, test } from '../src/test.ts'

const record = (stand: string, restsOn: string) => `# Warm-up study

## Goal
Find the fastest way to finish the test drive.

## What we are doing
We simulate the drive and try different schedules.

## Where we stand
${stand}
Rests on: ${restsOn}

## Results
Measured: time to finish the drive, in our simulation.
| What we tried | Test takes |
| --- | --- |
| Listed order | 560 s |
| Best order | 531 s |

## Waiting on you
### Q1: Can you share a measured warm-up curve?
Why: it decides how much a better order saves.

## Assumptions
### A1: The engine warms at a steady rate
Based on: one bench paper.
If wrong: the saving changes.

## Findings
### F1: A better order saves a third
Rests on: A1

### F2: A better order saves about a twentieth
Rests on: A1, S1
Replaces: F1 — the warm-up rate in F1 was invented

## Sources
### S1: Lodi et al. 2020
Link: https://doi.org/10.3390/app10113839
Read: parts (Figure 3)
Took: a measured warm-up rate.
Found by: engine coolant warm-up cold start

## Searches
- engine coolant warm-up cold start — OpenAlex, kept 1
`

test('the Findings tab shows the research record and flags a stale summary', async ({ page, project, agent, orx }) => {
  const listing = await page.request.get(`${orx.url}/api/projects/${project.id}/files`)
  await expect(listing).toBeOK()
  const { dir } = await listing.json() as { dir: string }
  const write = (text: string, out: string) => [
    `mkdir -p '${dir}'`,
    `cat > '${dir}/research.md' <<'RECORD'\n${text}RECORD`,
    `orx research check ${project.id} > '${dir}/${out}' 2>&1; echo "exit $?" >> '${dir}/${out}'`,
  ].join('\n')
  agent.script('Write the record.', [{ run: write(record('A better order saves a third.', 'F1'), 'stale.txt') }, { say: 'Record written.' }])
  agent.script('Fix the record.', [{ run: write(record('A better order barely helps.', 'F2'), 'fixed.txt') }, { say: 'Record fixed.' }])

  await project.open(page)
  await page.getByRole('button', { name: 'New tab' }).click()
  await page.getByRole('menuitem', { name: 'Findings' }).click()
  await expect(page.getByRole('heading', { name: 'No research record yet' })).toBeVisible()

  await send(page, 'Write the record.')
  await expect(page.getByText('Record written.', { exact: true })).toBeVisible({ timeout: 40_000 })
  await expect(page.getByText('Find the fastest way to finish the test drive.')).toBeVisible()
  const problems = page.getByText('Missing or out of date · 1')
  await problems.click()
  await expect(page.getByText('Out of date: it rests on F1, which F2 replaced. Rewrite the summary from F2.')).toBeVisible()
  const stale = await readFile(`${dir}/stale.txt`, 'utf8')
  expect(stale).toContain('research.md has 1 problem to fix:')
  expect(stale).toContain('exit 1')

  await page.getByText('Waiting on you · 1').waitFor()
  await page.getByText('Can you share a measured warm-up curve?').click()
  await expect(page.getByText('it decides how much a better order saves.')).toBeVisible()
  agent.script(/About Q1 in the research record/, [{ say: 'Answer noted.' }])
  await page.getByRole('textbox', { name: 'Your answer' }).fill('Yes, I will send one.')
  await page.getByRole('button', { name: 'Send answer' }).click()
  await expect(page.getByText('Sent to this chat. The question stays here until the agent updates the record.')).toBeVisible()
  await expect(page.getByText('Answer noted.', { exact: true })).toBeVisible({ timeout: 40_000 })
  await expect(page.getByText(/About Q1 in the research record \("Can you share a measured warm-up curve\?"\): Yes, I will send one\./)).toBeVisible()
  await page.getByText('The numbers').click()
  await expect(page.getByRole('cell', { name: '531 s' })).toBeVisible()

  await send(page, 'Fix the record.')
  await expect(page.getByText('Record fixed.', { exact: true })).toBeVisible({ timeout: 40_000 })
  await expect(page.getByText('A better order barely helps.')).toBeVisible()
  await expect(problems).toHaveCount(0)
  await page.getByText('How the answer moved · 1').click()
  await expect(page.getByText('Replaced by F2 · the warm-up rate in F1 was invented')).toBeVisible()
  await expect(page.getByRole('link', { name: 'Lodi et al. 2020' })).toHaveAttribute('href', 'https://doi.org/10.3390/app10113839')
  await expect(page.getByText('Found by: engine coolant warm-up cold start')).toBeVisible()
  expect(await readFile(`${dir}/fixed.txt`, 'utf8')).toContain('exit 0')

  await page.getByRole('button', { name: 'Open the record' }).click()
  await expect(page).toHaveURL(/research\.md/)
})

test.afterEach(({ orx }) => {
  const settings = path.join(orx.config, 'settings.json')
  writeFileSync(settings, JSON.stringify({ ...JSON.parse(readFileSync(settings, 'utf8')), requireResearchRecord: false }))
})

test('a chat cannot launch a run until the project has a clean research record', async ({ page, project, agent, runs, orx }) => {
  const settings = path.join(orx.config, 'settings.json')
  writeFileSync(settings, JSON.stringify({ ...JSON.parse(readFileSync(settings, 'utf8')), requireResearchRecord: true }))
  const listing = await page.request.get(`${orx.url}/api/projects/${project.id}/files`)
  await expect(listing).toBeOK()
  const { dir } = await listing.json() as { dir: string }
  const launch = `orx exp run "$(cat '${dir}/exp.id')" --backend local`
  const attempt = (name: string, before: string[]) => [
    `mkdir -p '${dir}'`,
    ...before,
    `${launch} > '${dir}/${name}.out' 2>&1; echo "exit $?" >> '${dir}/${name}.out'`,
  ].join('\n')
  const write = (text: string) => `cat > '${dir}/research.md' <<'RECORD'\n${text}RECORD`
  agent.script('Launch without a record.', [{ run: attempt('none', [
    `orx create-experiment ${project.id} --title Baseline --run-command '${runs.script([{ log: 'marker done' }])}' | sed -n 's/^ *id: *//p' > '${dir}/exp.id'`,
  ]) }, { say: 'First try made.' }])
  agent.script('Launch with a stale record.', [{ run: attempt('stale', [write(record('A better order saves a third.', 'F1'))]) }, { say: 'Second try made.' }])
  agent.script('Launch with a clean record.', [{ run: attempt('clean', [write(record('A better order barely helps.', 'F2'))]) }, { say: 'Third try made.' }])
  agent.script('marker done', [{ say: 'Baseline reported.' }])

  await project.open(page)
  await send(page, 'Launch without a record.')
  await expect(page.getByText('First try made.', { exact: true })).toBeVisible({ timeout: 40_000 })
  const none = readFileSync(`${dir}/none.out`, 'utf8')
  expect(none).toContain('Run not started. This project has no research record')
  expect(none).toContain(`${dir}/research.md`)
  expect(none).not.toContain('exit 0')

  await send(page, 'Launch with a stale record.')
  await expect(page.getByText('Second try made.', { exact: true })).toBeVisible({ timeout: 40_000 })
  const stale = readFileSync(`${dir}/stale.out`, 'utf8')
  expect(stale).toContain('- ## Where we stand: Out of date: it rests on F1, which F2 replaced.')
  expect(stale).not.toContain('exit 0')

  await send(page, 'Launch with a clean record.')
  await expect(page.getByText('Third try made.', { exact: true })).toBeVisible({ timeout: 40_000 })
  expect(readFileSync(`${dir}/clean.out`, 'utf8')).toContain('exit 0')
  await expect(page.getByText('Baseline reported.', { exact: true })).toBeVisible({ timeout: 40_000 })
})

test('the Cost tab counts turns, tool calls and failures of the project', async ({ page, project, agent }) => {
  agent.script('Check the record.', [{ run: `orx research check ${project.id}; true` }, { run: 'exit 3' }, { say: 'Checked.' }])
  await project.open(page)
  await send(page, 'Check the record.')
  await expect(page.getByText('Checked.', { exact: true })).toBeVisible({ timeout: 40_000 })

  await page.getByRole('button', { name: 'New tab' }).click()
  await page.getByRole('menuitem', { name: 'Cost' }).click()
  const sources = page.getByRole('table', { name: 'Who started the work' })
  await expect(sources.getByRole('row', { name: /^You 1/ })).toBeVisible()
  const tools = page.getByRole('table', { name: 'Tool calls' })
  await expect(tools.getByRole('row', { name: /orx research check 1/ })).toBeVisible()
  await expect(page.getByRole('table', { name: 'Turns spent on record-keeping and refused launches' }).getByRole('row', { name: /Keeping the research record 1/ })).toBeVisible()
  await expect(page.getByRole('table', { name: /Latest failures/ }).getByRole('row', { name: /exit 3/ })).toBeVisible()

  const orx = page.getByRole('table', { name: 'orx commands' })
  await expect(orx.getByRole('row', { name: /orx research check 1 1/ })).toBeVisible()
  await expect(page.getByRole('table', { name: /Latest failures/ }).getByRole('row', { name: /orx command.*no research record/ })).toBeVisible()

  await page.getByRole('button', { name: 'Last day' }).click()
  await expect(sources.getByRole('row', { name: /^You 1/ })).toBeVisible()
})
