import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, readFileSync } from 'node:fs'
import path from 'node:path'
import { DatabaseSync } from 'node:sqlite'
import { anything, checked, object, parse, record, string } from '../src/shape.ts'
import { expect, send, test } from '../src/test.ts'

test.afterEach(async ({ orx }) => {
  const { standbys } = await orx.call('standbys.get', null)
  for (const { id } of standbys) await orx.call('standbys.change', null, { action: 'remove', id })
})

test('the store and data folder are copied to a standby folder that only the user can set', async ({ page, project, agent, orx }, testInfo) => {
  const folder = path.join(orx.root, `standby-${project.id}`)
  mkdirSync(folder)
  const copy = path.join(folder, 'openresearch-standby')

  agent.script('Add a standby.', [
    { run: `orx standby add '${folder}' > '${folder}/agent.out' 2>&1; printf %s $? > '${folder}/agent.code'` },
    { say: 'Standby asked for.' },
  ])
  await project.open(page)
  await send(page, 'Add a standby.')
  await expect(page.getByText('Standby asked for.', { exact: true })).toBeVisible({ timeout: 40_000 })
  expect(readFileSync(path.join(folder, 'agent.code'), 'utf8')).not.toBe('0')
  expect(readFileSync(path.join(folder, 'agent.out'), 'utf8')).toContain('Only the user decides where copies of their research go.')
  expect((await orx.call('standbys.get', null)).standbys).toEqual([])

  await page.goto(`${orx.url}/projects/${project.id}/settings/compute`)
  const section = page.locator('[data-standbys]')
  await expect(section.getByText('No standby yet.')).toBeVisible()
  const input = section.getByRole('textbox', { name: 'Folder for a copy' })
  await input.fill('backup')
  await section.getByRole('button', { name: 'Add folder' }).click()
  await expect(section.getByRole('alert')).toContainText('A standby is an ssh machine, written `ssh:<name>`, or a folder with its full path')

  await input.fill(folder)
  await section.getByRole('button', { name: 'Add folder' }).click()
  const row = section.locator('tbody tr', { hasText: copy })
  await expect(row).toBeVisible()
  await expect.poll(async () => (await orx.call('standbys.get', null)).standbys.map((standby) => [standby.place, standby.copiedAt !== null, standby.copyError]), { timeout: 60_000 })
    .toEqual([[copy, true, null]])
  await expect(row.getByText('Not copied yet')).toBeHidden()
  await page.screenshot({ path: testInfo.outputPath('standby.png') })

  const store = new DatabaseSync(path.join(copy, 'home', 'store.db'), { readOnly: true })
  expect(store.prepare('select count(*) as n from local_projects where id = ?').get(project.id)).toEqual({ n: 1 })
  store.close()
  const manifest = parse(object({ dataDir: string }), readFileSync(path.join(copy, 'home', 'standby.json'), 'utf8'))
  expect(manifest.dataDir).toBe(orx.data)
  expect(existsSync(path.join(copy, 'home', 'settings.json'))).toBe(true)
  expect(existsSync(path.join(copy, 'data'))).toBe(true)
  expect(existsSync(path.join(copy, 'data', 'store.db'))).toBe(false)
  expect(existsSync(path.join(copy, 'data', 'agents'))).toBe(false)
  expect(existsSync(path.join(copy, 'data', 'standby-stage'))).toBe(false)

  await row.getByRole('button', { name: /^Stop copying to / }).click()
  await expect(section.getByText('No standby yet.')).toBeVisible()
  expect(existsSync(path.join(copy, 'home', 'store.db'))).toBe(true)
})

test('another computer takes over as the home from a standby copy', async ({ page, project, agent, orx }) => {
  const folder = path.join(orx.root, `takeover-${project.id}`)
  mkdirSync(folder)
  const copy = path.join(folder, 'openresearch-standby')
  agent.script('Say hello.', [{ say: 'Hello from the old home.' }])
  await project.open(page)
  await send(page, 'Say hello.')
  await expect(page.getByText('Hello from the old home.', { exact: true })).toBeVisible({ timeout: 40_000 })

  await orx.call('standbys.change', null, { action: 'add', target: folder })
  await expect.poll(async () => (await orx.call('standbys.get', null)).standbys.map((standby) => [standby.copiedAt !== null, standby.copyError]), { timeout: 60_000 })
    .toEqual([[true, null]])
  expect(await orx.call('home.get', null)).toMatchObject({ counter: 1, replacedBy: null })

  const home = path.join(folder, 'new-home')
  const env = { ...orx.env, HOME: home, XDG_CONFIG_HOME: path.join(home, '.config'), XDG_DATA_HOME: path.join(home, '.local', 'share'), XDG_CACHE_HOME: path.join(home, '.cache') }
  mkdirSync(home)
  const data = path.join(home, '.local', 'share', 'openresearch')
  const taken = spawnSync(orx.binary(), ['home', 'take-over', '--from', copy], { env, encoding: 'utf8' })
  expect(taken.stderr + taken.stdout).toContain('is the home now (takeover 2)')
  expect(taken.status).toBe(0)

  const store = new DatabaseSync(path.join(data, 'store.db'), { readOnly: true })
  expect(store.prepare('select counter, rehome, replaced_by from home_state').get()).toEqual({ counter: 2, rehome: 1, replaced_by: null })
  const { repo_path: repo } = checked(object({ repo_path: string }), store.prepare('select repo_path from local_projects where id = ?').get(project.id))
  store.close()
  expect(repo.startsWith(data)).toBe(true)
  expect(repo.endsWith('/')).toBe(false)
  expect(existsSync(repo)).toBe(true)
  expect(JSON.parse(readFileSync(path.join(home, '.orx', 'home.json'), 'utf8'))).toMatchObject({ counter: 2 })
  const settings = parse(record(anything), readFileSync(path.join(home, '.config', 'openresearch', 'settings.json'), 'utf8'))
  expect(settings.dataDir).toBeUndefined()

  const again = spawnSync(orx.binary(), ['home', 'take-over', '--from', copy], { env, encoding: 'utf8' })
  expect(again.status).not.toBe(0)
  expect(again.stderr).toContain('This computer already has a store')
})
