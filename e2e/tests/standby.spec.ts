import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, readFileSync } from 'node:fs'
import path from 'node:path'
import { DatabaseSync } from 'node:sqlite'
import { expect, send, test } from '../src/test.ts'

type Standbys = { standbys: { id: number; place: string; copiedAt: number | null; copyError: string | null }[] }

test.afterEach(async ({ orx }) => {
  const headers = { 'content-type': 'application/json', origin: orx.url }
  const { standbys } = await (await fetch(`${orx.url}/api/standbys`, { headers })).json() as Standbys
  for (const { id } of standbys) await fetch(`${orx.url}/api/standbys`, { method: 'POST', headers, body: JSON.stringify({ action: 'remove', id }) })
})

test('the store and data folder are copied to a standby folder that only the user can set', async ({ page, project, agent, orx }, testInfo) => {
  const api = async <T = unknown>(body?: object): Promise<T> => {
    const response = await fetch(`${orx.url}/api/standbys`, {
      method: body ? 'POST' : 'GET',
      headers: { 'content-type': 'application/json', origin: orx.url },
      body: body && JSON.stringify(body),
    })
    if (!response.ok) throw new Error(`${response.status} ${await response.text()}`)
    return (await response.json()) as T
  }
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
  expect((await api<Standbys>()).standbys).toEqual([])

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
  await expect.poll(async () => (await api<Standbys>()).standbys.map((standby) => [standby.place, standby.copiedAt !== null, standby.copyError]), { timeout: 60_000 })
    .toEqual([[copy, true, null]])
  await expect(row.getByText('Not copied yet')).toBeHidden()
  await page.screenshot({ path: testInfo.outputPath('standby.png') })

  const store = new DatabaseSync(path.join(copy, 'home', 'store.db'), { readOnly: true })
  expect(store.prepare('select count(*) as n from local_projects where id = ?').get(project.id)).toEqual({ n: 1 })
  store.close()
  const manifest = JSON.parse(readFileSync(path.join(copy, 'home', 'standby.json'), 'utf8')) as { dataDir: string; outside: Record<string, string> }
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
  const headers = { 'content-type': 'application/json', origin: orx.url }
  const folder = path.join(orx.root, `takeover-${project.id}`)
  mkdirSync(folder)
  const copy = path.join(folder, 'openresearch-standby')
  agent.script('Say hello.', [{ say: 'Hello from the old home.' }])
  await project.open(page)
  await send(page, 'Say hello.')
  await expect(page.getByText('Hello from the old home.', { exact: true })).toBeVisible({ timeout: 40_000 })

  expect((await fetch(`${orx.url}/api/standbys`, { method: 'POST', headers, body: JSON.stringify({ action: 'add', target: folder }) })).ok).toBe(true)
  await expect.poll(async () => ((await (await fetch(`${orx.url}/api/standbys`, { headers })).json()) as Standbys).standbys.map((standby) => [standby.copiedAt !== null, standby.copyError]), { timeout: 60_000 })
    .toEqual([[true, null]])
  expect(await (await fetch(`${orx.url}/api/home`, { headers })).json()).toMatchObject({ counter: 1, replacedBy: null })

  const home = path.join(folder, 'new-home')
  const env = { ...orx.env, HOME: home, XDG_CONFIG_HOME: path.join(home, '.config'), XDG_DATA_HOME: path.join(home, '.local', 'share'), XDG_CACHE_HOME: path.join(home, '.cache') }
  mkdirSync(home)
  const data = path.join(home, '.local', 'share', 'openresearch')
  const taken = spawnSync(orx.binary(), ['home', 'take-over', '--from', copy], { env, encoding: 'utf8' })
  expect(taken.stderr + taken.stdout).toContain('is the home now (takeover 2)')
  expect(taken.status).toBe(0)

  const store = new DatabaseSync(path.join(data, 'store.db'), { readOnly: true })
  expect(store.prepare('select counter, rehome, replaced_by from home_state').get()).toEqual({ counter: 2, rehome: 1, replaced_by: null })
  const { repo_path: repo } = store.prepare('select repo_path from local_projects where id = ?').get(project.id) as { repo_path: string }
  store.close()
  expect(repo.startsWith(data)).toBe(true)
  expect(repo.endsWith('/')).toBe(false)
  expect(existsSync(repo)).toBe(true)
  expect(JSON.parse(readFileSync(path.join(home, '.orx', 'home.json'), 'utf8'))).toMatchObject({ counter: 2 })
  const settings = JSON.parse(readFileSync(path.join(home, '.config', 'openresearch', 'settings.json'), 'utf8')) as Record<string, unknown>
  expect(settings.dataDir).toBeUndefined()

  const again = spawnSync(orx.binary(), ['home', 'take-over', '--from', copy], { env, encoding: 'utf8' })
  expect(again.status).not.toBe(0)
  expect(again.stderr).toContain('This computer already has a store')
})
