import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import type { RunStep } from '../src/run.ts'
import { present } from '../src/shape.ts'
import { expect as baseExpect, send, test } from '../src/test.ts'

const expect = baseExpect.configure({ timeout: 30_000 })

test('the Progress pane charts each experiment against the best so far', async ({ page, project, agent, runs, orx }) => {
  test.slow()
  const dir = path.join(orx.root, `progress-${project.id}`)
  mkdirSync(dir)
  writeFileSync(path.join(dir, 'view.xml'), '<signal name="val_loss" label="Val loss" better="lower" />\n<view headline="val_loss">\n  <stats of="val_loss" />\n</view>\n')
  const experiments: [string, string, RunStep[]][] = [
    ['Baseline', 'marker baseline', [{ log: 'marker baseline' }, { orx: { step: 1, of: 1, m: { val_loss: 0.9 } } }]],
    ['Wider layers', 'marker wider', [{ log: 'marker wider' }, { orx: { step: 1, of: 1, m: { val_loss: 0.7 } } }]],
    ['Higher learning rate', 'marker higher', [{ log: 'marker higher' }, { orx: { step: 1, of: 1, m: { val_loss: 0.8 } } }]],
    ['Broken loader', 'marker broken', [{ err: 'marker broken' }, { exit: 1 }]],
  ]
  await project.open(page)
  for (const [title, marker, steps] of experiments) {
    agent.script(`Run ${title}.`, [{ run: [
      'set -e',
      `id=$(orx create-experiment ${project.id} --title '${title}' --run-command '${runs.script(steps)}' | sed -n 's/^ *id: *//p')`,
      `orx exp view set "$id" --file ${dir}/view.xml`,
      'orx exp run "$id" --backend local',
    ].join('\n') }, { say: `${title} started.` }])
    agent.script(marker, [{ say: `${title} reported.` }])
    await send(page, `Run ${title}.`)
    await expect(page.getByText(`${title} reported.`, { exact: true })).toBeVisible({ timeout: 40_000 })
  }

  await page.getByRole('button', { name: 'New tab' }).click()
  await page.getByRole('menuitem', { name: 'Progress' }).click()
  const chart = page.getByRole('group', { name: 'Val loss by experiment' })
  await expect(chart).toBeVisible()

  const list = page.getByRole('table', { name: 'Experiments shown' })
  const titles = list.locator('tbody').getByRole('button')
  await expect(titles).toHaveText(['Broken loader', 'Higher learning rate', 'Wider layers', 'Baseline'])
  const numberHead = list.getByRole('columnheader', { name: '#' }).getByRole('button')
  await numberHead.click()
  await expect(titles).toHaveText(['Baseline', 'Wider layers', 'Higher learning rate', 'Broken loader'])
  await expect(list.getByRole('columnheader', { name: '#' })).toHaveAttribute('aria-sort', 'ascending')
  await numberHead.click()
  await numberHead.click()
  await expect(titles).toHaveText(['Broken loader', 'Higher learning rate', 'Wider layers', 'Baseline'])
  await expect(list.getByRole('row', { name: /Higher learning rate/ })).toContainText('Discarded')
  await expect(list.getByRole('row', { name: /Wider layers/ })).toContainText('Kept')

  const ticks = chart.locator('svg text').filter({ hasText: /^[1-4]$/ })
  await expect(ticks).toHaveText(['1', '2', '3', '4'])
  const [two, three] = await Promise.all([1, 2].map(async (index) => present(await ticks.nth(index).boundingBox())))
  await page.mouse.move(two.x - 6, two.y - 80)
  await page.mouse.down()
  await page.mouse.move(three.x + three.width + 6, three.y - 80, { steps: 5 })
  await page.mouse.up()
  await expect(ticks).toHaveText(['2', '3'])
  await page.getByRole('button', { name: 'Show all' }).click()
  await expect(ticks).toHaveText(['1', '2', '3', '4'])
  await page.mouse.move(two.x + two.width + 12, two.y - 80)
  await page.mouse.down()
  await page.mouse.move(three.x - 12, three.y - 80, { steps: 5 })
  await page.mouse.up()
  await expect(ticks).toHaveText(['2', '3'])
  await page.getByRole('button', { name: 'Show all' }).click()
  await expect(ticks).toHaveText(['1', '2', '3', '4'])
  await page.mouse.move(two.x - 6, two.y - 80)
  await page.mouse.down()
  await page.mouse.move(three.x + three.width + 6, three.y - 80, { steps: 5 })
  await page.mouse.up()
  await expect(ticks).toHaveText(['2', '3'])
  await page.reload()
  await expect(ticks).toHaveText(['2', '3'])
  await page.mouse.dblclick(two.x + 40, two.y - 20)
  await expect(ticks).toHaveText(['1', '2', '3', '4'])

  await chart.focus()
  await page.keyboard.press('End')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('region', { name: 'Higher learning rate' })).toBeVisible()
  await page.getByRole('button', { name: 'Progress', exact: true }).click()
  const broken = list.getByRole('button', { name: 'Broken loader' })
  await broken.focus()
  await page.keyboard.press('Enter')
  await expect(page.getByRole('region', { name: 'Broken loader' }).getByText('marker broken').first()).toBeVisible()

  await page.getByRole('button', { name: 'Progress', exact: true }).click()
  await page.getByRole('button', { name: 'Main metric' }).click()
  await page.getByRole('menuitem', { name: 'Val loss' }).click()
  await expect.poll(async () => (await orx.call('projects.settings', { id: project.id })).mainMetric).toEqual({ name: 'val_loss', label: 'Val loss', better: 'lower' })

  const read = (name: string) => readFileSync(path.join(dir, name), 'utf8').trim()
  writeFileSync(path.join(dir, 'other.xml'), '<signal name="accuracy" better="higher" />\n<signal name="val_loss" label="Val loss" better="lower" />\n<view headline="accuracy val_loss" />\n')
  agent.script('marker deeper', [{ say: 'Deeper stack reported.' }])
  agent.script('Run Deeper stack.', [{ run: [
    `id=$(orx create-experiment ${project.id} --title 'Deeper stack' --run-command '${runs.script([{ log: 'marker deeper' }, { orx: { step: 1, of: 1, m: { val_loss: 0.6 } } }])}' | sed -n 's/^ *id: *//p')`,
    `orx exp view set "$id" --file ${dir}/other.xml`,
    `orx exp run "$id" --backend local > ${dir}/refused.out 2>&1; printf %s $? > ${dir}/refused.code`,
    `orx exp view set "$id" --file ${dir}/view.xml`,
    `orx exp run "$id" --backend local > ${dir}/again.out 2>&1; printf %s $? > ${dir}/again.code`,
  ].join('\n') }, { say: 'Deeper stack started.' }])
  await send(page, 'Run Deeper stack.')
  await expect(page.getByText('Deeper stack reported.', { exact: true })).toBeVisible({ timeout: 40_000 })
  expect(read('refused.code')).not.toBe('0')
  expect(read('refused.out')).toContain('compares every experiment on `val_loss`')
  expect(read('refused.out')).toContain('<view headline="val_loss')
  expect(read('again.code')).toBe('0')
  await expect(list.getByRole('row', { name: /Deeper stack/ })).toContainText('Kept')
})

test('the Progress list credits each experiment with the gain its own runs report', async ({ page, project, agent, runs, orx }) => {
  test.slow()
  const dir = path.join(orx.root, `gain-${project.id}`)
  mkdirSync(dir)
  writeFileSync(path.join(dir, 'view.xml'), '<signal name="total" label="Store total" digits="0" better="lower" />\n<signal name="own" gain-of="total" digits="0" />\n<view headline="total">\n  <stats of="total own" />\n</view>\n')
  writeFileSync(path.join(dir, 'bad.xml'), '<signal name="total" better="lower" />\n<signal name="own" gain-of="missing" />\n<view headline="total" />\n')
  const experiments: [string, string, RunStep[]][] = [
    ['Own search', 'marker search', [{ log: 'marker search' }, { orx: { step: 1, of: 1, m: { total: 900, own: 4 } } }]],
    ['Late reader', 'marker reader', [{ log: 'marker reader' }, { orx: { step: 1, of: 1, m: { total: 700, own: 0 } } }]],
  ]
  await project.open(page)
  for (const [title, marker, steps] of experiments) {
    agent.script(`Run ${title}.`, [{ run: [
      `id=$(orx create-experiment ${project.id} --title '${title}' --run-command '${runs.script(steps)}' | sed -n 's/^ *id: *//p')`,
      `orx exp view set "$id" --file ${dir}/bad.xml > ${dir}/bad.out 2>&1`,
      `orx exp view set "$id" --file ${dir}/view.xml`,
      'orx exp run "$id" --backend local',
    ].join('\n') }, { say: `${title} started.` }])
    agent.script(marker, [{ say: `${title} reported.` }])
    await send(page, `Run ${title}.`)
    await expect(page.getByText(`${title} reported.`, { exact: true })).toBeVisible({ timeout: 40_000 })
  }
  expect(readFileSync(path.join(dir, 'bad.out'), 'utf8')).toContain('gain-of="missing" must name another signal this view declares')

  await page.getByRole('button', { name: 'New tab' }).click()
  await page.getByRole('menuitem', { name: 'Progress' }).click()
  const list = page.getByRole('table', { name: 'Experiments shown' })
  const search = list.getByRole('row', { name: /Own search/ })
  await expect(search).toContainText('Kept')
  await expect(search).toContainText('−4')
  const reader = list.getByRole('row', { name: /Late reader/ })
  await expect(reader).toContainText('Discarded')
  await expect(reader).toContainText('700')
})
