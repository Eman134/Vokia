// Medidas do sistema para o roteiro de recursos: CPU e memória da árvore do app de teste e contagem de compiladores.
import { spawn, spawnSync } from 'node:child_process'
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { sleep } from './cdp-comum.mjs'

const TICKS_PER_SECOND = 1e7
const MB = 1024 * 1024
const WEBVIEW_PROCESS = 'msedgewebview2.exe'
const CRATES_PER_BUILD = 24
const FUNCTIONS_PER_CRATE = 160
const SW_RESTORE = 9
const WINDOW_TITLE = 'Vokia (dev)'

function powershell(script) {
  const { stdout, stderr, status } = spawnSync('powershell', ['-NoProfile', '-NonInteractive', '-Command', script], { encoding: 'utf8', maxBuffer: 64 * MB })
  if (status !== 0) throw new Error(`powershell falhou: ${stderr}`)
  return stdout
}

function processes() {
  const rows = JSON.parse(powershell(`Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId,Name,ExecutablePath,CommandLine,PrivatePageCount,WorkingSetSize,@{n='Cpu';e={$_.KernelModeTime+$_.UserModeTime}} | ConvertTo-Json -Compress`))
  return rows.map((row) => ({ ...row, Cpu: Number(row.Cpu), PrivatePageCount: Number(row.PrivatePageCount), WorkingSetSize: Number(row.WorkingSetSize) }))
}

// Só o vokia.exe compilado para esta execução: o app do usuário pode estar aberto.
export function findApp() {
  const target = process.env.CARGO_TARGET_DIR.replaceAll('/', '\\').toLowerCase()
  return processes().find((row) => row.Name === 'vokia.exe' && row.ExecutablePath?.toLowerCase().startsWith(target))?.ProcessId ?? null
}

// O app e o WebView dele, sem os programas abertos nos terminais.
function appProcesses(rows, appPid) {
  const picked = new Map([[appPid, rows.find((row) => row.ProcessId === appPid)]])
  for (let grew = true; grew; ) {
    grew = false
    for (const row of rows) {
      if (row.Name !== WEBVIEW_PROCESS || picked.has(row.ProcessId) || !picked.has(row.ParentProcessId)) continue
      picked.set(row.ProcessId, row)
      grew = true
    }
  }
  return picked
}

export async function measure(appPid, durationMs) {
  const before = appProcesses(processes(), appPid)
  const startedAt = performance.now()
  await sleep(durationMs)
  const after = appProcesses(processes(), appPid)
  const seconds = (performance.now() - startedAt) / 1000
  const percent = (ticks) => Number(((ticks / TICKS_PER_SECOND / seconds) * 100).toFixed(1))
  const byProcess = {}
  let cpu = 0
  for (const [pid, row] of after) {
    const used = row.Cpu - (before.get(pid)?.Cpu ?? 0)
    const role = row.Name === WEBVIEW_PROCESS ? (/--type=(\S+)/.exec(row.CommandLine)?.[1] ?? 'browser') : 'vokia'
    byProcess[role] = Number(((byProcess[role] ?? 0) + percent(used)).toFixed(1))
    cpu += used
  }
  const total = (field) => Math.round([...after.values()].reduce((sum, row) => sum + row[field], 0) / MB)
  return { cpuPercentOfCore: percent(cpu), byProcess, privateMb: total('PrivatePageCount'), workingSetMb: total('WorkingSetSize') }
}

// Pelo título: o MainWindowHandle do processo às vezes aponta para uma janela auxiliar do Tauri.
function withWindow(action) {
  return powershell(`Add-Type -Namespace E2E -Name Win -MemberDefinition '
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern System.IntPtr FindWindow(string c, string t);
    [DllImport("user32.dll")] public static extern bool ShowWindowAsync(System.IntPtr h, int c);
    [DllImport("user32.dll")] public static extern bool IsIconic(System.IntPtr h);'
    $h = [E2E.Win]::FindWindow([NullString]::Value, '${WINDOW_TITLE}')
    if ($h -eq [System.IntPtr]::Zero) { throw 'janela de teste não encontrada' }
    ${action}`).trim()
}

export const restoreWindow = () => withWindow(`[E2E.Win]::ShowWindowAsync($h, ${SW_RESTORE}) | Out-Null`)
// Lido no Windows, não no app: mostra se alguém reabriu a janela no meio da medida.
export const isMinimized = () => withWindow('[E2E.Win]::IsIconic($h)') === 'True'

export const isRunning = (pid) => spawnSync('tasklist', ['/FI', `PID eq ${pid}`, '/NH'], { encoding: 'utf8' }).stdout.includes(` ${pid} `)
export const priorityOf = (pid) => powershell(`(Get-Process -Id ${pid}).PriorityClass`).trim()

// Projeto sintético de vários crates independentes: o cargo tem o que paralelizar e nada vem da rede.
export function writeCargoProject(dir) {
  const names = Array.from({ length: CRATES_PER_BUILD }, (_, index) => `parte${index}`)
  for (const name of names) {
    mkdirSync(join(dir, name, 'src'), { recursive: true })
    writeFileSync(join(dir, name, 'Cargo.toml'), `[package]\nname = "${name}"\nversion = "0.1.0"\nedition = "2021"\n`)
    const functions = Array.from({ length: FUNCTIONS_PER_CRATE }, (_, index) =>
      `pub fn f${index}(v: &[u64]) -> String { let mut m = std::collections::BTreeMap::new(); for (i, x) in v.iter().enumerate() { *m.entry(x.wrapping_mul(${index + 3})).or_insert(0u64) += i as u64; } format!("{m:?}") }`)
    writeFileSync(join(dir, name, 'src', 'lib.rs'), functions.join('\n'))
  }
  writeFileSync(join(dir, 'Cargo.toml'), `[workspace]\nresolver = "2"\nmembers = ${JSON.stringify(names)}\n[profile.dev]\nopt-level = 2\n`)
}

// Pico de compiladores e da memória deles enquanto os builds rodam. Um processo só, para a amostra não pesar no resultado.
export function watchCompilers(root) {
  const marker = root.replaceAll('/', '\\')
  const sampler = spawn('powershell', ['-NoProfile', '-NonInteractive', '-Command', `while ($true) { $p = @(Get-CimInstance Win32_Process -Filter "Name='rustc.exe'" | Where-Object { $_.CommandLine -like '*parte*' }); "$($p.Count) $(($p | Measure-Object PrivatePageCount -Sum).Sum)"; Start-Sleep -Milliseconds 300 }`], { cwd: marker })
  const peak = { compilers: 0, memoryMb: 0 }
  sampler.stdout.on('data', (chunk) => {
    for (const line of String(chunk).split('\n').filter((row) => row.trim())) {
      const [count, bytes] = line.trim().split(' ').map(Number)
      peak.compilers = Math.max(peak.compilers, count)
      peak.memoryMb = Math.max(peak.memoryMb, Math.round((bytes || 0) / MB))
    }
  })
  return () => {
    sampler.kill()
    return peak
  }
}
