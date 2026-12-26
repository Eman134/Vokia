// Re-teste do ciclo 3 dos anexos (CLI falsa). Uso via anexos-ciclo3-rodar.sh: node e2e/anexos-ciclo3.cdp.mjs <pre|run|post|report|restore> <fase>
// Fases: "falha-cli" (a: a CLI falha depois da mensagem gravada; a mensagem fica e sent_at continua preenchido)
// e "reabrir" (b: reabrir o app não apaga os arquivos de um anexo já enviado).
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { createCdp, selectBaseProject, sleep, waitUntil } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { createComposer } from './composer-comum.mjs'
import { chipsInfo, pasteFiles, userBubbleTexts, waitChips } from './anexos-comum.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-anexos-ciclo3'
const DATA_DIR = process.env.PERSIST_DATA_DIR ?? ''
const FAKE_DIR = join(OUT_DIR, 'fake')
const FAKE_CONFIG = join(FAKE_DIR, 'fake-config.json')
const FAKE_SESSIONS = join(FAKE_DIR, 'fake-sessions.jsonl')
const ATTACHMENTS_ROOT = join(DATA_DIR, 'attachments')
const STATE_PATH = join(OUT_DIR, 'estado-ciclo3.json')
const FAIL_TRIGGER = 'quebra'
const FAIL_TEXT = 'FALHA_CLI_E2E'
const MESSAGE = `${FAIL_TRIGGER} tudo com o anexo`
const FILE_NAME = 'quebra.txt'
const FILE_CONTENT = 'conteúdo do anexo enviado antes da falha'
const SETTLE_MS = 400
const UI_TIMEOUT_MS = 8000

const kit = createKit({
  identifier: process.env.IDENTIFIER ?? 'com.vokia.desktop.e2eanexosciclo3',
  dataDir: DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-anexos-ciclo3.md',
  title: 'Re-teste do ciclo 3 dos anexos (CLI falsa)',
  scriptName: 'anexos-ciclo3.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/anexos-ciclo3-rodar.sh',
})
const { check } = kit

const folderOf = (projectId, id) => join(ATTACHMENTS_ROOT, String(projectId), id)
const rowOf = (id) => kit.readDb(`SELECT id, sent_at FROM attachments WHERE id = '${id}'`)[0] ?? null
// A CLI falsa sai com erro antes de gravar o log de mensagens; o registro de spawn prova que ela foi chamada.
const spawnCount = () =>
  existsSync(FAKE_SESSIONS) ? readFileSync(FAKE_SESSIONS, 'utf8').split('\n').filter(Boolean).map((line) => JSON.parse(line)).filter((entry) => entry.ev === 'spawn').length : 0

async function runFalhaCli(cdp) {
  const { evaluate } = cdp
  const composer = createComposer(cdp)
  const project = await selectBaseProject(evaluate)
  await composer.installRequestLog()
  await composer.focus()
  await pasteFiles(evaluate, [{ name: FILE_NAME, text: FILE_CONTENT }])
  check('F0 anexo colado antes do envio', (await waitChips(evaluate, 1)) !== null)
  const chip = (await chipsInfo(evaluate))[0]
  check('F0 antes do envio o anexo está em rascunho (sent_at nulo)', rowOf(chip.id)?.sent_at === null, rowOf(chip.id))

  const spawnsBefore = spawnCount()
  await sendAndSettle(composer)
  check('F1 a CLI foi chamada para o pedido e falhou', spawnCount() > spawnsBefore, { spawnsBefore, depois: spawnCount() })
  const bubbles = await waitUntil(async () => {
    const texts = await userBubbleTexts(evaluate)
    return texts.some((text) => text.includes(MESSAGE)) ? texts : null
  }, UI_TIMEOUT_MS)
  check('F2 a mensagem do usuário fica no histórico mesmo com a falha da CLI', bubbles !== null, bubbles)
  const after = rowOf(chip.id)
  check('F3 sent_at continua preenchido depois da falha da CLI', after !== null && after.sent_at !== null, after)
  check('F4 a pasta do anexo enviado continua no disco', existsSync(folderOf(project.id, chip.id)), folderOf(project.id, chip.id))
  writeFileSync(STATE_PATH, JSON.stringify({ projectId: project.id, sentId: chip.id }))
}

async function sendAndSettle(composer) {
  const before = (await composer.sentRequests()).length
  await composer.focus()
  await composer.clear()
  await composer.type(MESSAGE)
  await composer.press('Enter')
  await waitUntil(async () => ((await composer.sentRequests()).length > before ? true : null), UI_TIMEOUT_MS)
  await sleep(SETTLE_MS * 2)
  await composer.waitIdle()
}

async function runReabrir(cdp) {
  const { evaluate } = cdp
  const state = JSON.parse(readFileSync(STATE_PATH, 'utf8'))
  await selectBaseProject(evaluate)
  check('R0 o app reabriu com o anexo enviado ainda na linha do banco', rowOf(state.sentId)?.sent_at != null, rowOf(state.sentId))
  check('R1 reabrir o app não apaga a pasta do anexo enviado', existsSync(folderOf(state.projectId, state.sentId)), folderOf(state.projectId, state.sentId))
  check('R2 reabrir o app não apaga o arquivo do anexo enviado', existsSync(join(folderOf(state.projectId, state.sentId), FILE_NAME)))
  const bubbles = await waitUntil(async () => {
    const texts = await userBubbleTexts(evaluate)
    return texts.some((text) => text.includes(MESSAGE)) ? texts : null
  }, UI_TIMEOUT_MS)
  check('R3 a mensagem enviada continua no histórico depois de reabrir', bubbles !== null, bubbles)
}

async function main() {
  if (MODE === 'report') return kit.report()
  if (MODE === 'restore' || MODE === 'post') return
  if (MODE === 'pre') {
    if (PHASE === 'falha-cli') kit.resetDataDir()
    mkdirSync(FAKE_DIR, { recursive: true })
    writeFileSync(join(FAKE_DIR, 'fake-log.jsonl'), '')
    // Só a fase de falha quebra a CLI; a de reabrir volta ao normal.
    writeFileSync(FAKE_CONFIG, JSON.stringify(PHASE === 'falha-cli' ? { fail: { match: FAIL_TRIGGER, text: FAIL_TEXT } } : {}))
    return
  }
  const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
  await cdp.connect()
  try {
    await cdp.waitForAppMount()
    await sleep(SETTLE_MS * 2)
    if (PHASE === 'falha-cli') await runFalhaCli(cdp)
    else await runReabrir(cdp)
  } finally {
    cdp.close()
  }
}

main().catch((error) => {
  check(`erro de execução na fase ${PHASE}`, false, String(error.stack ?? error))
  process.exitCode = 1
})
