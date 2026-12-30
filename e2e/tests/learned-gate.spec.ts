import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import type { RunStep } from '../src/run.ts'
import { anything, parse, record } from '../src/shape.ts'
import { expect as baseExpect, send, test } from '../src/test.ts'

const expect = baseExpect.configure({ timeout: 30_000 })

test.afterEach(({ orx }) => {
  const settings = path.join(orx.config, 'settings.json')
  const { requireLearnedSince: _, ...rest } = parse(record(anything), readFileSync(settings, 'utf8'))
  writeFileSync(settings, JSON.stringify(rest))
})

test('a chat cannot launch a run while an answered experiment of its own has no Learned line', async ({ page, project, agent, runs, orx }) => {
  test.slow()
  const dir = path.join(orx.root, `learned-${project.id}`)
  mkdirSync(dir)
  const settings = path.join(orx.config, 'settings.json')
  writeFileSync(settings, JSON.stringify({ ...JSON.parse(readFileSync(settings, 'utf8')), requireLearnedSince: 0 }))
  const read = (name: string) => readFileSync(path.join(dir, name), 'utf8').trim()

  await project.open(page)
  const launch = async (title: string, key: string, steps: RunStep[]) => {
    agent.script(`Run ${title}.`, [{ run: [
      `id=$(orx create-experiment ${project.id} --title '${title}' --description 'Does ${title} help?' --run-command '${runs.script(steps)}' | sed -n 's/^ *id: *//p')`,
      `printf %s "$id" > ${dir}/${key}.id`,
      `orx exp run "$id" --backend local > ${dir}/${key}.out 2>&1; printf %s $? > ${dir}/${key}.code`,
    ].join('\n') }, { say: `${title} tried.` }])
    await send(page, `Run ${title}.`)
    await expect(page.getByText(`${title} tried.`, { exact: true })).toBeVisible({ timeout: 40_000 })
  }

  agent.script('marker broken', [{ say: 'Broken loader reported.' }])
  await launch('Broken loader', 'broken', [{ err: 'marker broken' }, { exit: 1 }])
  await expect(page.getByText('Broken loader reported.', { exact: true })).toBeVisible({ timeout: 40_000 })
  expect(read('broken.code')).toBe('0')

  agent.script('marker wider', [{ say: 'Wider layers reported.' }])
  await launch('Wider layers', 'wider', [{ log: 'marker wider' }])
  await expect(page.getByText('Wider layers reported.', { exact: true })).toBeVisible({ timeout: 40_000 })
  expect(read('wider.code')).toBe('0')

  await launch('Deeper stack', 'deeper', [{ log: 'marker deeper' }])
  expect(read('deeper.code')).not.toBe('0')
  const refusal = read('deeper.out')
  expect(refusal).toContain('does not say what it taught')
  expect(refusal).toContain(read('wider.id'))
  expect(refusal).not.toContain(read('broken.id'))

  agent.script('marker deeper', [{ say: 'Deeper stack reported.' }])
  agent.script('Record what Wider layers taught.', [{ run: [
    `orx exp desc ${read('wider.id')} --set 'Does Wider layers help?\n\nLearned: wider layers lower the validation loss, so the next round builds on them.'`,
    `orx exp run ${read('deeper.id')} --backend local > ${dir}/again.out 2>&1; printf %s $? > ${dir}/again.code`,
  ].join('\n') }, { say: 'Deeper stack launched.' }])
  await send(page, 'Record what Wider layers taught.')
  await expect(page.getByText('Deeper stack launched.', { exact: true })).toBeVisible({ timeout: 40_000 })
  expect(read('again.code')).toBe('0')
  await expect(page.getByText('Deeper stack reported.', { exact: true })).toBeVisible({ timeout: 40_000 })
})
