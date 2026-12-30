import { spawnSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'
import { join } from 'node:path'

const root = fileURLToPath(new URL('../', import.meta.url))
const alias = process.argv[2]
/** @type {(command: string, args: string[], options?: import('node:child_process').SpawnSyncOptions) => import('node:child_process').SpawnSyncReturns<string | Buffer>} */
const run = (command, args, options = {}) => {
  const result = spawnSync(command, args, { cwd: root, stdio: 'inherit', ...options })
  if (result.status !== 0) throw new Error(`${command} ${args.join(' ')} failed`)
  return result
}

try {
  if (!alias || alias.startsWith('-')) throw new Error('Usage: node scripts/install-fork-remote.mjs <ssh machine>')
  const machine = spawnSync('ssh', [alias, 'uname -sm'], { encoding: 'utf8' })
  if (machine.status !== 0) throw new Error(`Could not reach ${alias}: ${machine.stderr.trim()}`)
  const [system, arch] = machine.stdout.trim().split(' ')
  if (system !== 'Linux' || !['x86_64', 'aarch64'].includes(arch)) throw new Error(`${alias} is ${machine.stdout.trim()}; this script installs on x86_64 or aarch64 Linux`)
  const target = `${arch}-unknown-linux-musl`
  run('pnpm', ['-C', 'ui', 'build'])
  run('node', ['scripts/build-host.mjs'])
  run('cargo', ['zigbuild', '--release', '--locked', '--bin', 'orx', '--target', target], { env: { ...process.env, ORX_EMBED_HOST_DIR: join(root, 'target/host-binaries') } })
  run('ssh', [alias, 'mkdir -p ~/.local/bin'])
  run('rsync', ['-a', join(root, 'target', target, 'release/orx'), `${alias}:.local/bin/orx.new`])
  run('ssh', [alias, 'chmod +x ~/.local/bin/orx.new && mv ~/.local/bin/orx.new ~/.local/bin/orx && ~/.local/bin/orx --no-telemetry version'])
  console.info(`orx from this checkout is installed on ${alias} at ~/.local/bin/orx`)
} catch (error) {
  console.error(error instanceof Error ? error.message : error)
  process.exitCode = 1
}
