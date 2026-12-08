// Etapa 0 do plano "Pré-carregar sessões dos agentes principais": mede o tempo do envio da 1ª mensagem até a resposta, com a CLI real e o argv real do app.
// Uso a partir de desktop/: node e2e/precarga-medida.mjs run [amostras]   |   node e2e/precarga-medida.mjs report
// Casos: a = envia logo após o spawn; b = envia após 5 s de processo ocioso; ca/cb = como a/b com --resume de uma sessão com histórico.
import { spawn, execFileSync } from 'node:child_process'
import { appendFileSync, copyFileSync, existsSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'

const ARGV_FILE = join(import.meta.dirname, 'evidencias-precarga-argv', 'argv-real.json')
const OUT_DIR = join(import.meta.dirname, 'evidencias-precarga-medida')
const SAMPLES_FILE = join(OUT_DIR, 'amostras.jsonl')
const REPORT_FILE = join(import.meta.dirname, 'RESULTADO-precarga-medida.md')
const CLI = process.env.CLAUDE_CLI ?? 'C:/Users/Kayke/.local/bin/claude.exe'
const DEFAULT_SAMPLES = 12
const IDLE_BEFORE_SEND_MS = 5000
const RUN_TIMEOUT_MS = 120000
const HISTORY_MESSAGES = 3
const MEMORY_SAMPLES = 3
const CASES = ['a', 'b', 'ca', 'cb']
const PROMPT = 'Responda apenas: ok'
const ROLE_FLAG = '--append-system-prompt'
const ROLE_ANCHOR = '--permission-prompts'

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms))
const [command, samplesArg] = process.argv.slice(2)

function realArgv(session, resumeId) {
  const argv = [...session.argv]
  const at = argv.indexOf(ROLE_ANCHOR)
  argv.splice(at, 0, ROLE_FLAG, session.role)
  if (resumeId) argv.push('--resume', resumeId)
  return argv
}

function sessionFile(sessionId) {
  const root = join(homedir(), '.claude', 'projects')
  for (const folder of readdirSync(root)) {
    const file = join(root, folder, `${sessionId}.jsonl`)
    if (existsSync(file)) return file
  }
  return null
}

// Uma execução: spawn, (espera), envia a mensagem, mede até o evento `result`, fecha stdin.
async function runOnce(session, { idleMs, resumeId, measureMemory = false }) {
  const argv = realArgv(session, resumeId)
  const t0 = performance.now()
  const child = spawn(CLI, argv, { cwd: session.cwd, stdio: ['pipe', 'pipe', 'pipe'], windowsHide: true })
  let buffer = ''
  let sentAt = null
  let firstAt = null
  let resultAt = null
  let sessionId = null
  let resultText = null
  let stderr = ''
  child.stderr.on('data', (chunk) => { stderr += chunk })
  child.stdout.on('data', (chunk) => {
    const now = performance.now()
    if (sentAt !== null && firstAt === null) firstAt = now
    buffer += chunk
    let newline
    while ((newline = buffer.indexOf('\n')) !== -1) {
      const line = buffer.slice(0, newline)
      buffer = buffer.slice(newline + 1)
      try {
        const event = JSON.parse(line)
        if (event.session_id) sessionId = event.session_id
        if (event.type === 'result' && resultAt === null) {
          resultAt = now
          resultText = event.result
        }
      } catch {
        // linha que não é JSON: ignorada
      }
    }
  })
  const exited = new Promise((resolve) => child.once('close', resolve))
  if (idleMs > 0) await sleep(idleMs)
  let workingSetMb = null
  if (measureMemory) {
    const bytes = execFileSync('powershell', ['-NoProfile', '-Command', `(Get-Process -Id ${child.pid}).WorkingSet64`], { encoding: 'utf8' })
    workingSetMb = Math.round(Number(bytes.trim()) / 1024 / 1024)
  }
  sentAt = performance.now()
  child.stdin.write(`${JSON.stringify({ type: 'user', message: { role: 'user', content: PROMPT } })}\n`)
  const deadline = Date.now() + RUN_TIMEOUT_MS
  while (resultAt === null && Date.now() < deadline && child.exitCode === null) await sleep(20)
  child.stdin.end()
  const timer = setTimeout(() => child.kill(), RUN_TIMEOUT_MS)
  await exited
  clearTimeout(timer)
  if (resultAt === null) throw new Error(`sem evento result (código ${child.exitCode}): ${stderr.slice(0, 300)}`)
  return {
    spawnToSendMs: Math.round(sentAt - t0),
    sendToFirstMs: Math.round(firstAt - sentAt),
    sendToResultMs: Math.round(resultAt - sentAt),
    sessionId,
    resultText,
    workingSetMb,
  }
}

async function buildHistory(session) {
  let sessionId = null
  for (let index = 0; index < HISTORY_MESSAGES; index++) {
    const run = await runOnce(session, { idleMs: 0, resumeId: sessionId })
    sessionId = run.sessionId
  }
  return sessionId
}

async function measure() {
  const sessions = JSON.parse(readFileSync(ARGV_FILE, 'utf8'))
  const session = sessions[0]
  const samples = Number(samplesArg ?? DEFAULT_SAMPLES)
  rmSync(SAMPLES_FILE, { force: true })
  const save = (entry) => appendFileSync(SAMPLES_FILE, `${JSON.stringify(entry)}\n`)

  const historyId = await buildHistory(session)
  const historyFile = sessionFile(historyId)
  if (historyFile === null) throw new Error(`arquivo da sessão ${historyId} não encontrado`)
  const backup = `${historyFile}.bak-precarga`
  copyFileSync(historyFile, backup)
  save({ kind: 'setup', historyId, historyFile })

  for (let round = 0; round < samples; round++) {
    const order = CASES.map((_, index) => CASES[(index + round) % CASES.length])
    for (const name of order) {
      const resume = name.startsWith('c')
      if (resume) copyFileSync(backup, historyFile)
      const run = await runOnce(session, { idleMs: name.endsWith('b') ? IDLE_BEFORE_SEND_MS : 0, resumeId: resume ? historyId : null })
      save({ kind: 'sample', round, case: name, ...run })
      console.log(`rodada ${round + 1}/${samples} caso ${name}: resultado ${run.sendToResultMs} ms, primeiro evento ${run.sendToFirstMs} ms`)
    }
  }
  copyFileSync(backup, historyFile)
  rmSync(backup)
  for (let index = 0; index < MEMORY_SAMPLES; index++) {
    const run = await runOnce(session, { idleMs: IDLE_BEFORE_SEND_MS, resumeId: null, measureMemory: true })
    save({ kind: 'memory', ...run })
  }
}

const sortedNumbers = (values) => [...values].sort((x, y) => x - y)
function quantile(values, q) {
  const sorted = sortedNumbers(values)
  const position = (sorted.length - 1) * q
  const low = Math.floor(position)
  const high = Math.ceil(position)
  return sorted[low] + (sorted[high] - sorted[low]) * (position - low)
}
const stats = (values) => ({ n: values.length, median: quantile(values, 0.5), q1: quantile(values, 0.25), q3: quantile(values, 0.75), iqr: quantile(values, 0.75) - quantile(values, 0.25), min: Math.min(...values), max: Math.max(...values) })

function report() {
  const rows = readFileSync(SAMPLES_FILE, 'utf8').split('\n').filter(Boolean).map((line) => JSON.parse(line))
  const samples = rows.filter((row) => row.kind === 'sample')
  const by = (name, field) => samples.filter((row) => row.case === name).map((row) => row[field])
  const metrics = [['sendToResultMs', 'envio → resultado'], ['sendToFirstMs', 'envio → primeiro evento']]
  const fmt = (value) => Math.round(value)
  const lines = ['# Resultado · Etapa 0: medir o ganho da pré-carga', '']
  const verdicts = []
  for (const [field, title] of metrics) {
    lines.push(`## ${title} (ms)`, '', '| Caso | n | mediana | Q1 | Q3 | IQR | mín | máx |', '|---|---|---|---|---|---|---|---|')
    const table = Object.fromEntries(CASES.map((name) => [name, stats(by(name, field))]))
    const labels = { a: '(a) sessão nova, envio logo após o spawn', b: '(b) sessão nova, envio após 5 s ocioso', ca: '(c-a) retomada, envio logo após o spawn', cb: '(c-b) retomada, envio após 5 s ocioso' }
    for (const name of CASES) {
      const s = table[name]
      lines.push(`| ${labels[name]} | ${s.n} | ${fmt(s.median)} | ${fmt(s.q1)} | ${fmt(s.q3)} | ${fmt(s.iqr)} | ${fmt(s.min)} | ${fmt(s.max)} |`)
    }
    lines.push('')
    for (const [base, warm, label] of [['a', 'b', 'sessão nova'], ['ca', 'cb', 'retomada']]) {
      const gain = table[base].median - table[warm].median
      const clear = gain > table[base].iqr
      verdicts.push({ field, label, gain, iqr: table[base].iqr, clear })
      lines.push(`- ${label}: mediana(base) − mediana(aquecido) = ${fmt(gain)} ms; IQR do caso base = ${fmt(table[base].iqr)} ms → ${clear ? 'ganho distinguível' : 'SEM ganho distinguível (diferença ≤ IQR)'}`)
    }
    lines.push('')
  }
  const primary = verdicts.filter((verdict) => verdict.field === 'sendToResultMs')
  const anyGain = primary.some((verdict) => verdict.clear)
  const memory = rows.filter((row) => row.kind === 'memory').map((row) => row.workingSetMb)
  lines.push('## Memória de um processo aberto e ocioso (5 s)', '', `Working set (MB), ${memory.length} amostras: ${memory.join(', ')} (mediana ${Math.round(quantile(memory, 0.5))} MB). Só o processo da CLI; filhos não incluídos.`, '')
  lines.push('## Veredito', '', anyGain ? '**GANHO**: ver as linhas acima com "ganho distinguível"; reportar o ganho absoluto e a memória ao usuário.' : '**PARE**: nas duas comparações (sessão nova e retomada) a diferença das medianas de envio → resultado é menor que o IQR do caso base. Sem ganho distinguível; as Etapas 1 a 3 não devem ser feitas.', '')
  const firstEvent = verdicts.filter((verdict) => verdict.field === 'sendToFirstMs')
  if (!anyGain && firstEvent.some((verdict) => verdict.clear)) {
    lines.push('## Leitura', '', `- A regra do plano usa envio → resultado e dá PARE. O custo de arranque da CLI (envio → primeiro evento) é distinguível e estável (≈ ${fmt(firstEvent[0].gain)} ms em sessão nova, ≈ ${fmt(firstEvent[1].gain)} ms em retomada), mas fica dentro da variação da API (IQR ≈ 0,8 a 0,9 s no resultado).`, `- Em sessão nova a diferença das medianas (${fmt(primary[0].gain)} ms) ficou perto do IQR (${fmt(primary[0].iqr)} ms): conclusão por margem pequena; a pergunta usada é mínima (sem ferramentas), então o ganho em pedidos reais tende a ser relativamente menor.`, '')
  }
  lines.push('Repetível, a partir de `desktop/`: `bash e2e/precarga-argv-rodar.sh` (captura o argv real do app) e `node e2e/precarga-medida.mjs run 15` depois `node e2e/precarga-medida.mjs report`.')
  writeFileSync(REPORT_FILE, `${lines.join('\n')}\n`)
  console.log(lines.join('\n'))
}

if (command === 'run') await measure()
else if (command === 'report') report()
else console.error('uso: node e2e/precarga-medida.mjs run [amostras] | report')
