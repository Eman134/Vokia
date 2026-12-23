// Recusa de permissão com motivo (AP-1), com CLI falsa e cartão real. Uso via permissao-motivo-rodar.sh:
// node e2e/permissao-motivo.cdp.mjs <pre|run|post|report|restore> <fase>
// Cada cenário pede um comando ao agente; o cartão de permissão real recebe a decisão pela UI e o fake registra a message do deny.
import { existsSync, mkdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { createCdp, createInvoke, selectBaseProject, sleep, waitUntil, BASE_PROJECT_FOLDER } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { createComposer } from './composer-comum.mjs'
import { STORE } from './store-acessor.mjs'
import { ask, cardCount, decide, decisionFor, NO_CARD_WAIT_MS, sendRequest } from './permissao-comum.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-permissao-motivo'
const DATA_DIR = process.env.PERSIST_DATA_DIR ?? ''
const FAKE_DIR = join(OUT_DIR, 'fake')
const FAKE_SESSIONS = join(FAKE_DIR, 'fake-sessions.jsonl')
const DENIED = 'O usuário negou este comando.'
const MAX_REASON = 500
const SETTLE_MS = 400

const kit = createKit({
  identifier: process.env.IDENTIFIER ?? 'com.vokia.desktop.e2eapmotivo',
  dataDir: DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-permissao-motivo.md',
  title: 'Recusa de permissão com motivo (AP-1)',
  scriptName: 'permissao-motivo.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/permissao-motivo-rodar.sh',
})
const { check } = kit

async function cenario(cdp, composer, { id, command, reason, button = 'Negar', expected }) {
  const shown = await ask(cdp, composer, command)
  check(`${id} o cartão de permissão aparece para "${command}"`, shown)
  await decide(cdp, { reason, button })
  await composer.waitIdle()
  const decision = decisionFor(OUT_DIR, command)
  check(`${id} a CLI recebeu a decisão esperada`, decision !== null && decision.message === expected, decision)
  return decision
}

async function run(cdp) {
  const { evaluate } = cdp
  const invoke = createInvoke(evaluate)
  const composer = createComposer(cdp)
  const project = await selectBaseProject(evaluate)
  await composer.installRequestLog()
  await composer.focus()

  // SO_CENARIO=8 roda só o caso de fronteira (re-teste pontual).
  if (process.env.SO_CENARIO === '8') {
    await cenario(cdp, composer, { id: '8', command: 'git branch ramo-borda', reason: `${'b'.repeat(499)}📁x`, expected: `${DENIED} Motivo: ${'b'.repeat(499)}📁` })
    return
  }

  await cenario(cdp, composer, { id: '1', command: 'git branch ramo-motivo', reason: 'use a pasta docs', expected: `${DENIED} Motivo: use a pasta docs` })
  await cenario(cdp, composer, { id: '2', command: 'git branch ramo-sem-motivo', expected: DENIED })
  await cenario(cdp, composer, { id: '3', command: 'git branch ramo-espacos', reason: '   ', expected: DENIED })
  const longo = 'a'.repeat(501)
  await cenario(cdp, composer, { id: '4', command: 'git branch ramo-longo', reason: longo, expected: `${DENIED} Motivo: ${'a'.repeat(MAX_REASON)}` })
  await cenario(cdp, composer, { id: '5', command: 'git branch ramo-emoji', reason: 'use a pasta docs 📁 ok', expected: `${DENIED} Motivo: use a pasta docs 📁 ok` })

  // 6: depois de negar com motivo, o mesmo comando volta a perguntar; ao permitir, a sessão lembra e não pergunta de novo.
  const command6 = 'git branch ramo-depois'
  await cenario(cdp, composer, { id: '6a', command: command6, reason: 'tente outro ramo', expected: `${DENIED} Motivo: tente outro ramo` })
  const askedAgain = await ask(cdp, composer, command6)
  check('6b depois da negativa com motivo, o mesmo comando pergunta de novo', askedAgain)
  await decide(cdp, { button: 'Permitir' })
  await composer.waitIdle()
  const ranFile = join(BASE_PROJECT_FOLDER, `ran-${command6.toLowerCase().replace(/[^a-z0-9]+/g, '_')}.txt`)
  const linesBefore = existsSync(ranFile) ? readFileSync(ranFile, 'utf8').split('\n').filter(Boolean).length : 0
  check('6c permitir depois da negativa executa o comando (arquivo de execução)', linesBefore >= 1, ranFile)
  await sendRequest(cdp, composer, command6)
  const cardAgain = await waitUntil(async () => ((await cardCount(evaluate)) > 0 ? true : null), NO_CARD_WAIT_MS)
  await composer.waitIdle()
  const linesAfter = readFileSync(ranFile, 'utf8').split('\n').filter(Boolean).length
  check('6d com a aprovação da sessão, o terceiro pedido igual não pergunta de novo e roda', cardAgain === null && linesAfter === linesBefore + 1, { cardAgain, linesBefore, linesAfter })

  // 7: o motivo não entra no banco nem no console do agente.
  const sentinel = `SENTINELA_AP1_${Math.floor(Math.random() * 1e9)}`
  await cenario(cdp, composer, { id: '7a', command: 'git branch ramo-sentinela', reason: sentinel, expected: `${DENIED} Motivo: ${sentinel}` })
  const tables = kit.readDb(`SELECT name FROM sqlite_master WHERE type = 'table'`).map((row) => row.name)
  const inDb = tables.filter((table) => kit.readDb(`SELECT * FROM "${table}"`).some((row) => JSON.stringify(row).includes(sentinel)))
  check('7b o motivo não aparece em nenhuma tabela do banco', inDb.length === 0, inDb)
  const consoleEntries = await invoke('agent_console', { projectId: project.id, agent: 'ember' })
  check('7c o motivo não aparece no console do agente', consoleEntries.err === undefined && !JSON.stringify(consoleEntries.ok ?? []).includes(sentinel), consoleEntries.err ?? consoleEntries.ok?.length)
  check('7d o motivo não aparece no feed do time', !(await evaluate(`JSON.stringify(${STORE('team')}.feed)`)).includes(sentinel))

  // 8 (extra, fronteira de corte): 499 letras + emoji; o corte por caracteres não pode partir o emoji.
  const borda = `${'b'.repeat(499)}📁x`
  const oitoCmd = 'git branch ramo-borda'
  await cenario(cdp, composer, { id: '8', command: oitoCmd, reason: borda, expected: `${DENIED} Motivo: ${'b'.repeat(499)}📁` })
}

async function main() {
  if (MODE === 'report') return kit.report()
  if (MODE === 'restore' || MODE === 'post') return
  if (MODE === 'pre') {
    kit.resetDataDir()
    mkdirSync(FAKE_DIR, { recursive: true })
    return
  }
  const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
  await cdp.connect()
  try {
    await cdp.waitForAppMount()
    await sleep(SETTLE_MS * 2)
    await run(cdp)
  } finally {
    cdp.close()
  }
}

main().catch((error) => {
  check(`erro de execução na fase ${PHASE}`, false, String(error.stack ?? error))
  process.exitCode = 1
})
