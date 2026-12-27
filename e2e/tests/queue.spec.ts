import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { expect as baseExpect, send, test } from '../src/test.ts'

const expect = baseExpect.configure({ timeout: 30_000 })

test.afterEach(async ({ orx }) => {
  const settings = path.join(orx.config, 'settings.json')
  writeFileSync(settings, JSON.stringify({ ...JSON.parse(readFileSync(settings, 'utf8')), queueRuns: false }))
  const response = await fetch(`${orx.url}/api/machines`, {
    method: 'POST',
    headers: { 'content-type': 'application/json', origin: orx.url },
    body: JSON.stringify({ id: 'local', dedicatedCpus: null, hours: null, held: false, stopAtEnd: false }),
  })
  baseExpect(response.ok).toBe(true)
})

type Queue = {
  open: { label: string; state: string; reason: string | null }[]
  recent: { label: string; state: string; runId: string | null }[]
  machines: { id: string; cpus: number | null; dedicatedCpus: number | null; usedCpus: number; runs: string[]; waiting: number }[]
}

test('a run past a machine’s slots waits in the queue and starts by itself when one frees', async ({ page, project, agent, runs, orx }, testInfo) => {
  test.slow()
  const dir = path.join(orx.root, `queue-${project.id}`)
  mkdirSync(dir)
  const read = (name: string) => readFileSync(path.join(dir, name), 'utf8').trim()
  const settings = path.join(orx.config, 'settings.json')
  writeFileSync(settings, JSON.stringify({ ...JSON.parse(readFileSync(settings, 'utf8')), queueRuns: true }))
  const api = async <T = unknown>(route: string, body?: object): Promise<T> => {
    const response = await fetch(`${orx.url}${route}`, {
      method: body ? 'POST' : 'GET',
      headers: { 'content-type': 'application/json', origin: orx.url },
      body: body && JSON.stringify(body),
    })
    if (!response.ok) throw new Error(`${route}: ${response.status} ${await response.text()}`)
    return (await response.json()) as T
  }

  const set = await api<Queue>('/api/machines', { id: 'local', dedicatedCpus: 2 })
  expect(set.machines.find((machine) => machine.id === 'local')?.dedicatedCpus).toBe(2)

  const gate = `queue-first-${project.id}`
  const ask = (title: string, key: string, script: string, extra = '') => [
    `id=$(orx create-experiment ${project.id} --title '${title}' --description 'Does ${title} help?' --run-command '${script}' | sed -n 's/^ *id: *//p')`,
    `orx exp run "$id" --backend local ${extra} > ${dir}/${key}.out 2>&1; printf %s $? > ${dir}/${key}.code`,
  ].join('\n')
  agent.script('Run both lanes.', [{ run: [
    ask('First lane', 'first', runs.script([{ hold: gate }, { log: 'marker first' }]), '--cpus 2'),
    ask('Second lane', 'second', runs.script([{ log: 'marker second' }])),
    ask('Third lane', 'third', 'echo never', '--cpus 3'),
    `orx queue > ${dir}/queue.out 2>&1`,
  ].join('\n') }, { say: 'Both lanes asked for.' }])
  agent.script('marker first', [{ say: 'First lane reported.' }])
  agent.script('marker second', [{ say: 'Second lane reported.' }])

  await project.open(page)
  await send(page, 'Run both lanes.')
  await expect(page.getByText('Both lanes asked for.', { exact: true })).toBeVisible({ timeout: 40_000 })

  expect(read('first.code')).toBe('0')
  expect(read('first.out')).toContain('submitted')
  expect(read('second.code')).toBe('0')
  const label = /Queued as (Q\d+) \(number 1 in line\): needs 1 core\(s\); 0 of 2 free on this computer\./.exec(read('second.out'))?.[1]
  expect(label, read('second.out')).toBeTruthy()
  expect(read('third.code')).not.toBe('0')
  expect(read('third.out')).toContain('it needs 3 core(s) and this computer gives orx 2')
  expect(read('queue.out')).toContain('this computer: 1 running, cores 2 of 2 in use, GPUs 0 of')
  expect(read('queue.out')).toContain(`${label}  waiting  Second lane  on this computer`)

  const waiting = await api<Queue>('/api/queue')
  expect(waiting.open.map((entry) => [entry.label, entry.state])).toEqual([[label, 'waiting']])

  const queued = page.locator('[data-run-queue]')
  await expect(queued).toContainText(/Waiting to start: \D?1/)
  await expect(queued.locator(`[data-queued-run="${label}"]`)).toContainText('Second lane')
  await expect(queued.getByText('needs 1 core(s); 0 of 2 free on this computer')).toBeVisible()
  await expect(queued.getByRole('button', { name: 'Remove from queue' })).toBeAttached()
  await page.screenshot({ path: testInfo.outputPath('queued.png') })

  runs.release(gate)
  await expect(page.getByText('First lane reported.', { exact: true })).toBeVisible({ timeout: 40_000 })
  await expect(page.getByText('Second lane reported.', { exact: true })).toBeVisible({ timeout: 40_000 })
  const done = await api<Queue>('/api/queue')
  expect(done.open).toEqual([])
  expect(done.recent.find((entry) => entry.label === label)).toMatchObject({ state: 'started', runId: expect.any(String) })
  await api('/api/machines', { id: 'local', dedicatedCpus: null })
})

test('with queueing off, a run past a machine’s slots is refused and nothing waits', async ({ page, project, agent, runs, orx }) => {
  test.slow()
  const dir = path.join(orx.root, `queue-off-${project.id}`)
  mkdirSync(dir)
  const settings = path.join(orx.config, 'settings.json')
  writeFileSync(settings, JSON.stringify({ ...JSON.parse(readFileSync(settings, 'utf8')), queueRuns: false }))
  const read = (name: string) => readFileSync(path.join(dir, name), 'utf8').trim()
  const api = async <T = unknown>(route: string, body?: object): Promise<T> => {
    const response = await fetch(`${orx.url}${route}`, {
      method: body ? 'POST' : 'GET',
      headers: { 'content-type': 'application/json', origin: orx.url },
      body: body && JSON.stringify(body),
    })
    if (!response.ok) throw new Error(`${route}: ${response.status} ${await response.text()}`)
    return (await response.json()) as T
  }
  await api('/api/machines', { id: 'local', dedicatedCpus: 1 })

  const gate = `queue-off-${project.id}`
  const ask = (title: string, key: string, script: string) => [
    `id=$(orx create-experiment ${project.id} --title '${title}' --run-command '${script}' | sed -n 's/^ *id: *//p')`,
    `orx exp run "$id" --backend local > ${dir}/${key}.out 2>&1; printf %s $? > ${dir}/${key}.code`,
  ].join('\n')
  agent.script('Run both lanes.', [{ run: [
    ask('First lane', 'first', runs.script([{ hold: gate }, { log: 'marker held lane' }])),
    ask('Second lane', 'second', 'echo never'),
  ].join('\n') }, { say: 'Both lanes asked for.' }])
  agent.script('marker held lane', [{ say: 'Held lane reported.' }])

  await project.open(page)
  await send(page, 'Run both lanes.')
  await expect(page.getByText('Both lanes asked for.', { exact: true })).toBeVisible({ timeout: 40_000 })

  expect(read('first.code')).toBe('0')
  expect(read('second.code')).not.toBe('0')
  expect(read('second.out')).toContain('This run was not started: needs 1 core(s); 0 of 1 free on this computer.')
  expect((await api<Queue>('/api/queue')).open).toEqual([])
  await api('/api/machines', { id: 'local', dedicatedCpus: null })
  runs.release(gate)
  await expect(page.getByText('Held lane reported.', { exact: true })).toBeVisible({ timeout: 40_000 })
})

test('a machine’s hours, run order and queue commands hold runs back until they may start', async ({ page, project, agent, orx }, testInfo) => {
  test.slow()
  const dir = path.join(orx.root, `queue-hours-${project.id}`)
  mkdirSync(dir)
  const read = (name: string) => readFileSync(path.join(dir, name), 'utf8').trim()
  const settings = path.join(orx.config, 'settings.json')
  writeFileSync(settings, JSON.stringify({ ...JSON.parse(readFileSync(settings, 'utf8')), queueRuns: true }))
  const api = async <T = unknown>(route: string, body?: object): Promise<T> => {
    const response = await fetch(`${orx.url}${route}`, {
      method: body ? 'POST' : 'GET',
      headers: { 'content-type': 'application/json', origin: orx.url },
      body: body && JSON.stringify(body),
    })
    if (!response.ok) throw new Error(`${route}: ${response.status} ${await response.text()}`)
    return (await response.json()) as T
  }

  const now = new Date()
  const minute = now.getHours() * 60 + now.getMinutes()
  const from = (minute + 120) % 1440
  const until = (minute + 180) % 1440
  const clock = (value: number) => `${String(Math.floor(value / 60)).padStart(2, '0')}:${String(value % 60).padStart(2, '0')}`
  await api('/api/machines', { id: 'local', hours: { from, until } })

  const create = (title: string, command: string) =>
    `orx create-experiment ${project.id} --title '${title}' --description 'Does ${title} help?' --run-command '${command}' | sed -n 's/^ *id: *//p'`
  const label = (file: string) => `$(sed -n 's/.*Queued as \\(Q[0-9]*\\).*/\\1/p' ${dir}/${file})`
  agent.script('Queue the night runs.', [{ run: [
    `a=$(${create('Night run', 'echo "marker cores=$ORX_CPUS"')})`,
    `orx exp run "$a" --backend local --cpus 2 > ${dir}/a.out 2>&1`,
    `b=$(${create('Follow-up', 'echo never')})`,
    `orx exp run "$b" --backend local --after-ok ${label('a.out')} > ${dir}/b.out 2>&1`,
    `c=$(${create('Side run', 'echo never')})`,
    `orx exp run "$c" --backend local > ${dir}/c.out 2>&1`,
    `orx queue first ${label('c.out')} > ${dir}/first.out 2>&1`,
    `orx queue hold ${label('c.out')} > ${dir}/hold.out 2>&1`,
    `orx queue > ${dir}/queue.out 2>&1`,
    `orx queue release ${label('c.out')} >> ${dir}/hold.out 2>&1`,
    `orx queue cancel ${label('c.out')} > ${dir}/cancel.out 2>&1`,
    `orx queue cancel ${label('b.out')} >> ${dir}/cancel.out 2>&1`,
    `printf %s ${label('a.out')} > ${dir}/a.label`,
  ].join('\n') }, { say: 'Night runs queued.' }])
  agent.script('marker cores=2', [{ say: 'Night run reported two cores.' }])

  await project.open(page)
  await send(page, 'Queue the night runs.')
  await expect(page.getByText('Night runs queued.', { exact: true })).toBeVisible({ timeout: 40_000 })

  const hours = `this computer is only on from ${clock(from)} to ${clock(until)}`
  expect(read('a.out')).toContain(hours)
  expect(read('b.out')).toContain(`waiting for ${read('a.label')}`)
  expect(read('first.out')).toContain('first done')
  expect(read('queue.out')).toContain(`on from ${clock(from)} to ${clock(until)}; runs start only then`)
  expect(read('queue.out')).toMatch(/Q\d+ {2}held {2}Side run/)
  expect(read('cancel.out').match(/cancel done/g)).toHaveLength(2)

  const waiting = await api<Queue>('/api/queue')
  expect(waiting.open.map((entry) => [entry.label, entry.state, entry.reason])).toEqual([[read('a.label'), 'waiting', hours]])
  await expect(page.locator('[data-run-queue]').getByText(hours)).toBeVisible()

  await page.goto(`${orx.url}/projects/${project.id}/settings/compute`)
  const row = page.locator('[data-run-machines] tbody tr', { hasText: 'this computer' })
  await expect(row.getByLabel(/is on from/)).toHaveValue(clock(from))
  await page.screenshot({ path: testInfo.outputPath('room-for-runs.png'), fullPage: true })
  await row.getByLabel(/is on from/).fill('')
  await row.getByLabel(/is on until/).fill('')
  await row.getByLabel(/Cores for runs on/).focus()

  await expect.poll(async () => (await api<Queue>('/api/queue')).open, { timeout: 40_000 }).toEqual([])
  await page.goBack()
  await expect(page.getByText('Night run reported two cores.', { exact: true })).toBeVisible({ timeout: 40_000 })
})

type Stuck = { label: string; cause: string; saved: boolean; resumable: boolean; attempt: number; room: string[] }

test('only the user restarts a run whose machine is held, and it continues from its checkpoint', async ({ page, project, agent, runs, orx }, testInfo) => {
  test.slow()
  const dir = path.join(orx.root, `queue-restart-${project.id}`)
  mkdirSync(dir)
  const read = (name: string) => readFileSync(path.join(dir, name), 'utf8').trim()
  const settings = path.join(orx.config, 'settings.json')
  writeFileSync(settings, JSON.stringify({ ...JSON.parse(readFileSync(settings, 'utf8')), queueRuns: true }))
  const api = async <T = unknown>(route: string, body?: object): Promise<T> => {
    const response = await fetch(`${orx.url}${route}`, {
      method: body ? 'POST' : 'GET',
      headers: { 'content-type': 'application/json', origin: orx.url },
      body: body && JSON.stringify(body),
    })
    if (!response.ok) throw new Error(`${route}: ${response.status} ${await response.text()}`)
    return (await response.json()) as T
  }

  const gate = `queue-restart-${project.id}`
  const command = [
    'found=$(cat "$ORX_CHECKPOINT_DIR/step" 2>/dev/null || echo none)',
    'echo 7 > "$ORX_CHECKPOINT_DIR/step"',
    'echo "marker attempt=$ORX_ATTEMPT found=$found"',
    `[ "$ORX_ATTEMPT" != 1 ] || ${runs.script([{ hold: gate }])}`,
  ].join('; ')
  agent.script('Start the long run.', [{ run: [
    `id=$(orx create-experiment ${project.id} --title 'Long run' --description 'Does a long run survive?' --run-command '${command}' | sed -n 's/^ *id: *//p')`,
    `orx exp run "$id" --backend local --resumable > ${dir}/run.out 2>&1`,
  ].join('\n') }, { say: 'Long run asked for.' }])
  agent.script('Try to restart it.', [{ run: `orx queue restart $(cat ${dir}/label) > ${dir}/agent.out 2>&1; printf %s $? > ${dir}/agent.code` }, { say: 'Tried.' }])
  agent.script('marker attempt=1 found=none', [{ say: 'First attempt ended.' }])
  agent.script('marker attempt=2 found=7', [{ say: 'Second attempt found the checkpoint.' }])

  await project.open(page)
  await send(page, 'Start the long run.')
  await expect(page.getByText('Long run asked for.', { exact: true })).toBeVisible({ timeout: 40_000 })
  await runs.reached(gate)

  const started = await api<Queue & { stuck: Stuck[] }>('/api/queue')
  expect(started.stuck).toEqual([])
  const label = started.recent.find((entry) => entry.state === 'started')!.label
  writeFileSync(path.join(dir, 'label'), label)

  await api('/api/machines', { id: 'local', held: true })
  const held = await api<{ stuck: Stuck[] }>('/api/queue')
  expect(held.stuck).toMatchObject([{ label, cause: 'held', saved: true, resumable: true, attempt: 1, room: [] }])
  const box = page.locator('[data-run-stuck]')
  await expect(box.locator(`[data-stuck-run="${label}"]`)).toContainText('Long run')
  await expect(box.getByText('Continues from its saved checkpoints')).toBeVisible()
  await expect(box.getByText('No machine has room for it right now')).toBeVisible()
  await page.screenshot({ path: testInfo.outputPath('stuck.png') })

  await send(page, 'Try to restart it.')
  await expect(page.getByText('Tried.', { exact: true })).toBeVisible({ timeout: 40_000 })
  expect(read('agent.code')).not.toBe('0')
  expect(read('agent.out')).toContain('Only the user restarts a run.')

  await api('/api/queue', { id: label, action: 'restart', machine: 'local' })
  await expect
    .poll(async () => (await api<Queue>('/api/queue')).open.map((entry) => [entry.label, entry.state, entry.reason]))
    .toEqual([[label, 'waiting', 'this computer is held']])
  await expect(page.getByText('First attempt ended.', { exact: true })).toBeVisible({ timeout: 40_000 })

  await api('/api/machines', { id: 'local', held: false })
  await expect(page.getByText('Second attempt found the checkpoint.', { exact: true })).toBeVisible({ timeout: 40_000 })
  const done = await api<Queue & { stuck: Stuck[] }>('/api/queue')
  expect(done.stuck).toEqual([])
  expect(done.open).toEqual([])
})

test('a run is stopped when its machine’s hours end, and only the user restarts it', async ({ page, project, agent, runs, orx }, testInfo) => {
  test.slow()
  const dir = path.join(orx.root, `queue-stop-${project.id}`)
  mkdirSync(dir)
  const settings = path.join(orx.config, 'settings.json')
  writeFileSync(settings, JSON.stringify({ ...JSON.parse(readFileSync(settings, 'utf8')), queueRuns: true }))
  const api = async <T = unknown>(route: string, body?: object): Promise<T> => {
    const response = await fetch(`${orx.url}${route}`, {
      method: body ? 'POST' : 'GET',
      headers: { 'content-type': 'application/json', origin: orx.url },
      body: body && JSON.stringify(body),
    })
    if (!response.ok) throw new Error(`${route}: ${response.status} ${await response.text()}`)
    return (await response.json()) as T
  }

  const gate = `queue-stop-${project.id}`
  const command = [
    'found=$(cat "$ORX_CHECKPOINT_DIR/step" 2>/dev/null || echo none)',
    'echo 4 > "$ORX_CHECKPOINT_DIR/step"',
    'echo "marker attempt=$ORX_ATTEMPT found=$found"',
    `[ "$ORX_ATTEMPT" != 1 ] || ${runs.script([{ hold: gate }])}`,
  ].join('; ')
  agent.script('Start the evening run.', [{ run: [
    `id=$(orx create-experiment ${project.id} --title 'Evening run' --description 'Does an evening run survive the night?' --run-command '${command}' | sed -n 's/^ *id: *//p')`,
    `orx exp run "$id" --backend local --resumable > ${dir}/run.out 2>&1`,
  ].join('\n') }, { say: 'Evening run asked for.' }])
  agent.script(/was stopped because this computer's hours ended/, [{ say: 'Told that the hours ended.' }])
  agent.script('marker attempt=1 found=none', [{ say: 'First attempt ended.' }])
  agent.script('marker attempt=2 found=4', [{ say: 'Second attempt found the checkpoint.' }])

  await project.open(page)
  await send(page, 'Start the evening run.')
  await expect(page.getByText('Evening run asked for.', { exact: true })).toBeVisible({ timeout: 40_000 })
  await runs.reached(gate)
  const label = (await api<Queue>('/api/queue')).recent.find((entry) => entry.state === 'started')!.label

  const now = new Date()
  const minute = now.getHours() * 60 + now.getMinutes()
  const from = (minute + 120) % 1440
  const until = (minute + 180) % 1440
  const clock = (value: number) => `${String(Math.floor(value / 60)).padStart(2, '0')}:${String(value % 60).padStart(2, '0')}`
  await api('/api/machines', { id: 'local', hours: { from, until } })
  expect((await api<{ stuck: Stuck[] }>('/api/queue')).stuck).toEqual([])

  await api('/api/machines', { id: 'local', stopAtEnd: true })
  await expect
    .poll(async () => (await api<{ stuck: Stuck[] }>('/api/queue')).stuck, { timeout: 90_000 })
    .toMatchObject([{ label, cause: 'hours', saved: true, resumable: true, attempt: 1 }])
  await expect(page.getByText('Told that the hours ended.', { exact: true })).toBeVisible({ timeout: 40_000 })
  await expect(page.getByText('First attempt ended.', { exact: true })).toBeVisible({ timeout: 40_000 })
  const box = page.locator('[data-run-stuck]')
  await expect(box.locator(`[data-stuck-run="${label}"]`)).toContainText('hours ended')
  await page.screenshot({ path: testInfo.outputPath('stopped.png') })

  await api('/api/queue', { id: label, action: 'restart', machine: 'local' })
  await expect
    .poll(async () => (await api<Queue>('/api/queue')).open.map((entry) => [entry.label, entry.state, entry.reason]))
    .toEqual([[label, 'waiting', `this computer is only on from ${clock(from)} to ${clock(until)}`]])

  await api('/api/machines', { id: 'local', hours: null })
  await expect(page.getByText('Second attempt found the checkpoint.', { exact: true })).toBeVisible({ timeout: 40_000 })
  const done = await api<Queue & { stuck: Stuck[] }>('/api/queue')
  expect(done.stuck).toEqual([])
  expect(done.open).toEqual([])
})

test('a run asked for with --any-machine starts on another machine when its own cannot take it', async ({ page, project, agent, orx }) => {
  test.slow()
  const dir = path.join(orx.root, `queue-any-${project.id}`)
  mkdirSync(dir)
  const read = (name: string) => readFileSync(path.join(dir, name), 'utf8').trim()
  const settings = path.join(orx.config, 'settings.json')
  writeFileSync(settings, JSON.stringify({ ...JSON.parse(readFileSync(settings, 'utf8')), queueRuns: true }))
  const api = async <T = unknown>(route: string, body?: object): Promise<T> => {
    const response = await fetch(`${orx.url}${route}`, {
      method: body ? 'POST' : 'GET',
      headers: { 'content-type': 'application/json', origin: orx.url },
      body: body && JSON.stringify(body),
    })
    if (!response.ok) throw new Error(`${route}: ${response.status} ${await response.text()}`)
    return (await response.json()) as T
  }
  await api('/api/machines', { id: 'local', held: false })
  await api('/api/machines', { id: 'ssh:farbox', held: true })

  const create = (title: string) =>
    `orx create-experiment ${project.id} --title '${title}' --description 'Does ${title} help?' --run-command 'echo "marker ${title} ran"' | sed -n 's/^ *id: *//p'`
  agent.script('Ask for a run on the far box.', [{ run: [
    `id=$(${create('Pinned')})`,
    `orx exp run "$id" --backend ssh --host farbox --cpus 1 > ${dir}/pinned.out 2>&1`,
    `orx queue cancel $(sed -n 's/.*Queued as \\(Q[0-9]*\\).*/\\1/p' ${dir}/pinned.out) > ${dir}/cancel.out 2>&1`,
  ].join('\n') }, { say: 'Pinned run asked for.' }])
  agent.script('Ask for a run on any machine.', [{ run: [
    `id=$(${create('Roaming')})`,
    `orx exp run "$id" --backend ssh --host farbox --cpus 1 --any-machine > ${dir}/roaming.out 2>&1`,
  ].join('\n') }, { say: 'Roaming run asked for.' }])
  agent.script('marker Roaming ran', [{ say: 'Roaming run finished.' }])

  await project.open(page)
  await send(page, 'Ask for a run on the far box.')
  await expect(page.getByText('Pinned run asked for.', { exact: true })).toBeVisible({ timeout: 40_000 })
  expect(read('pinned.out')).toContain('farbox is held')
  expect((await api<Queue>('/api/queue')).open).toEqual([])

  await send(page, 'Ask for a run on any machine.')
  await expect(page.getByText('Roaming run asked for.', { exact: true })).toBeVisible({ timeout: 40_000 })
  await expect(page.getByText('Roaming run finished.', { exact: true })).toBeVisible({ timeout: 40_000 })
  expect(read('roaming.out')).not.toContain('Queued')
  expect(read('roaming.out')).toContain('farbox cannot take it now, so it starts on this computer')
  const after = await api<Queue>('/api/queue')
  expect(after.open).toEqual([])
  await api('/api/machines', { id: 'ssh:farbox', held: false })
})
