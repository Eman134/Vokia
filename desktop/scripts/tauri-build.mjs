import { spawnSync } from 'node:child_process'
import { createRequire } from 'node:module'
import path from 'node:path'

const TAURI_CLI = createRequire(import.meta.url).resolve('@tauri-apps/cli/tauri.js')

// O tauri-action chama o script com o subcomando `build` na frente.
const args = process.argv.slice(2).filter((arg, index) => index > 0 || arg !== 'build')
const targetIndex = args.findIndex((arg) => arg === '--target' || arg === '-t')
const targetTriple = targetIndex >= 0 ? args[targetIndex + 1] : ''

const cliName = process.platform === 'win32' ? 'vokia-cli.exe' : 'vokia-cli'
const cliPath = path.posix.join('target', targetTriple, 'release', cliName)

function runTauri(...tauriArgs) {
  const { status } = spawnSync(process.execPath, [TAURI_CLI, ...tauriArgs], { stdio: 'inherit' })
  if (status !== 0) {
    process.exit(status ?? 1)
  }
}

// `tauri build` já compila todos os binários, mas o build.rs exige que os recursos declarados existam.
// Por isso o vokia-cli só entra como recurso no empacotamento, depois de compilado.
runTauri('build', '--no-bundle', ...args)
runTauri('bundle', '--config', JSON.stringify({ bundle: { resources: { [cliPath]: cliName } } }), ...args)
