import { spawnSync } from 'node:child_process'
import path from 'node:path'

const args = process.argv.slice(2)
const targetIndex = args.findIndex((arg) => arg === '--target' || arg === '-t')
const targetTriple = targetIndex >= 0 ? args[targetIndex + 1] : undefined

const isWindows = process.platform === 'win32'
const cliName = isWindows ? 'vokia-cli.exe' : 'vokia-cli'
const cliPath = targetTriple
  ? path.posix.join('target', targetTriple, 'release', cliName)
  : path.posix.join('target', 'release', cliName)

const cargoArgs = ['build', '--release', '--bin', 'vokia-cli', '--manifest-path', 'src-tauri/Cargo.toml']
if (targetTriple) {
  cargoArgs.push('--target', targetTriple)
}

const cargoResult = spawnSync('cargo', cargoArgs, { stdio: 'inherit', shell: isWindows })
if (cargoResult.status !== 0) {
  process.exit(cargoResult.status ?? 1)
}

const resourceConfig = JSON.stringify({
  bundle: {
    resources: {
      [cliPath]: cliName,
    },
  },
})

const tauriBin = isWindows ? 'npx.cmd' : 'npx'
const tauriResult = spawnSync(tauriBin, ['tauri', 'build', '--config', resourceConfig, ...args], {
  stdio: 'inherit',
  shell: isWindows,
})
process.exit(tauriResult.status ?? 1)
