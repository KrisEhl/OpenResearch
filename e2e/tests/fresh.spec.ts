import { readFile } from 'node:fs/promises'
import { expect, send, test } from '../src/test.ts'

const record = (restsOn: string, next: string) => `# Warm-up study

## Goal
Find the fastest way to finish the test drive.

## What we are doing
We simulate the drive and try different schedules.

## Where we stand
A better order saves a little.
Rests on: F1

## Findings
### F1: A better order saves about a twentieth
Rests on: ${restsOn}

## Next
- ${next}

## Duties
### T1: Keep the submission in step with the best order
Owner: director
Until: the deadline

## Decisions
### D1: Stopped keeping the dashboard
Why: the Findings tab shows the same.

## Assumptions
### A1: The engine warms at a steady rate
Based on: one bench paper.
If wrong: the saving changes.
`

test('the record holds duties and decisions and is checked against runs and the queue', async ({ page, project, agent, orx }) => {
  const listing = await page.request.get(`${orx.url}/api/projects/${project.id}/files`)
  await expect(listing).toBeOK()
  const { dir } = await listing.json() as { dir: string }
  const write = (text: string, out: string) => [
    `mkdir -p '${dir}'`,
    `cat > '${dir}/research.md' <<'RECORD'\n${text}RECORD`,
    `orx research check ${project.id} > '${dir}/${out}' 2>&1; echo "exit $?" >> '${dir}/${out}'`,
  ].join('\n')
  agent.script('Write the record.', [{ run: write(record('A1, run no-such-run', 'Wait for Q987654.'), 'wrong.txt') }, { say: 'Record written.' }])
  agent.script('Fix the record.', [{ run: write(record('A1', 'Try a second order.'), 'fixed.txt') }, { say: 'Record fixed.' }])

  await project.open(page)
  await page.getByRole('button', { name: 'New tab' }).click()
  await page.getByRole('menuitem', { name: 'Findings' }).click()
  await send(page, 'Write the record.')
  await expect(page.getByText('Record written.', { exact: true })).toBeVisible({ timeout: 40_000 })
  const wrong = await readFile(`${dir}/wrong.txt`, 'utf8')
  expect(wrong).toContain('F1: Rests on run no-such-run, and this project has no experiment with that slug.')
  expect(wrong).toContain('## Next: Names Q987654, which is not in the queue.')
  expect(wrong).toContain('exit 1')
  await page.getByText('Standing duties · 1').click()
  await expect(page.getByText('Keep the submission in step with the best order')).toBeVisible()
  await expect(page.getByText('Owner: director')).toBeVisible()
  await page.getByText('Decisions · 1').click()
  await expect(page.getByText('Stopped keeping the dashboard')).toBeVisible()

  await send(page, 'Fix the record.')
  await expect(page.getByText('Record fixed.', { exact: true })).toBeVisible({ timeout: 40_000 })
  const fixed = await readFile(`${dir}/fixed.txt`, 'utf8')
  expect(fixed).toContain('has no problems')
  expect(fixed).toContain('exit 0')
})

test('starting a chat fresh drops the conversation and briefs the agent from what is stored', async ({ page, project, agent, orx }, testInfo) => {
  const listing = await page.request.get(`${orx.url}/api/projects/${project.id}/files`)
  await expect(listing).toBeOK()
  const { dir } = await listing.json() as { dir: string }
  agent.script('Write the record, zebra-token.', [
    { run: `mkdir -p '${dir}'\ncat > '${dir}/research.md' <<'RECORD'\n${record('A1', 'Try a second order.')}RECORD` },
    { say: 'Record written.' },
  ])
  agent.script(/about to start this chat fresh/, [{ say: 'Record and handoff note are up to date.' }])
  agent.script(/^(?![\s\S]*zebra-token)[\s\S]*This chat was started fresh by the user/, [{ say: 'Read the record. Carrying on with the second order.' }])

  await project.open(page)
  await send(page, 'Write the record, zebra-token.')
  await expect(page.getByText('Record written.', { exact: true })).toBeVisible({ timeout: 40_000 })

  await send(page, '/fresh')
  const dialog = page.getByRole('dialog')
  await expect(dialog.getByText('Start this chat fresh?')).toBeVisible()
  await expect(dialog.getByText(/The agent first gets one turn to update the research record/)).toBeVisible()
  await page.screenshot({ path: testInfo.outputPath('fresh-dialog.png') })
  await dialog.getByRole('button', { name: 'Start fresh' }).click()

  await expect(page.getByText('Record and handoff note are up to date.', { exact: true })).toBeVisible({ timeout: 40_000 })
  await expect(page.locator('[data-chat-fresh]')).toHaveText('Started fresh from the research record', { timeout: 40_000 })
  await expect(page.getByText('Read the record. Carrying on with the second order.', { exact: true })).toBeVisible({ timeout: 40_000 })
  await page.screenshot({ path: testInfo.outputPath('fresh-started.png') })
})
