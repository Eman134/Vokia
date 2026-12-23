// Etapa 50B, critério 5: agents.json corrompido faz a carga mostrar o erro e o arquivo não é sobrescrito.
// Uso (via time-dinamico-falha-rodar.sh): node e2e/time-dinamico-falha.cdp.mjs <pre|run|post>
import { copyFileSync, existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { createCdp, waitUntil } from './cdp-comum.mjs'
import { sha256 } from './apoio-fases.mjs'

const [MODE] = process.argv.slice(2)
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2e50b'
const DATA_DIR = join(process.env.APPDATA ?? '', IDENTIFIER)
const AGENTS_FILE = join(DATA_DIR, 'agents.json')
const OUT_DIR = 'e2e/evidencias-50b'
const BACKUP_FILE = join(OUT_DIR, 'agents.original.json')
const PRE_FILE = join(OUT_DIR, 'pre-falha.json')
const CORRUPT_CONTENT = '{"version":1,"agents":['
const STARTUP_ERROR_PREFIX = 'Não foi possível iniciar a Vokia: Não foi possível carregar o time de '
const STARTUP_TIMEOUT_MS = 30000
const results = []

function check(name, passed, detail = '') {
  results.push({ name, passed: Boolean(passed), detail })
  console.log(`${passed ? 'PASSOU' : 'FALHOU'} | ${name}${passed ? '' : ` | ${JSON.stringify(detail)}`}`)
}

function pre() {
  if (!DATA_DIR.endsWith(IDENTIFIER)) throw new Error(`diretório de dados inesperado: ${DATA_DIR}`)
  mkdirSync(OUT_DIR, { recursive: true })
  if (!existsSync(BACKUP_FILE) && existsSync(AGENTS_FILE)) copyFileSync(AGENTS_FILE, BACKUP_FILE)
  writeFileSync(AGENTS_FILE, CORRUPT_CONTENT)
  const stat = statSync(AGENTS_FILE)
  writeFileSync(PRE_FILE, JSON.stringify({ sha: sha256(AGENTS_FILE), size: stat.size, mtimeMs: stat.mtimeMs }))
}

async function run() {
  const before = JSON.parse(readFileSync(PRE_FILE, 'utf8'))
  const cdp = createCdp({ port: 9222, appUrlPrefix: 'http://localhost:1420' })
  await cdp.connect()
  const text = await waitUntil(async () => {
    const body = await cdp.evaluate('document.body.innerText')
    return body.includes('Não foi possível iniciar') ? body : null
  }, STARTUP_TIMEOUT_MS)
  check('carga com agents.json corrompido mostra "Não foi possível iniciar a Vokia: Não foi possível carregar o time de …agents.json"', text !== null && text.includes(STARTUP_ERROR_PREFIX) && text.includes('agents.json'), text?.slice(0, 300))
  const stat = statSync(AGENTS_FILE)
  check('o arquivo corrompido não foi sobrescrito (mesmos bytes, tamanho e mtime)', sha256(AGENTS_FILE) === before.sha && stat.size === before.size && stat.mtimeMs === before.mtimeMs, { sha: sha256(AGENTS_FILE) === before.sha, size: stat.size, mtimeMs: stat.mtimeMs === before.mtimeMs })
  check('a tela de erro não lista agentes nem usa "undefined"', text !== null && !text.includes('Kairo') && !text.includes('undefined'), text?.slice(0, 200))
  cdp.close()
  writeFileSync(join(OUT_DIR, 'time-dinamico-falha-resultados.json'), JSON.stringify(results, null, 2))
  const failed = results.filter((r) => !r.passed)
  console.log(`RESUMO | ${results.length - failed.length} de ${results.length} PASSOU`)
  process.exitCode = failed.length === 0 ? 0 : 1
}

function post() {
  if (existsSync(BACKUP_FILE)) copyFileSync(BACKUP_FILE, AGENTS_FILE)
}

const MODES = { pre, run, post }
Promise.resolve(MODES[MODE]?.()).catch((error) => {
  console.error(error)
  process.exitCode = 1
})
