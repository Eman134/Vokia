// Roteiro A dos anexos, com CLI falsa (sem custo). Uso via anexos-rodar.sh: node e2e/anexos.cdp.mjs <pre|run|post|report|restore> <fase>
// Fases: "anexar" (colar, limites, outro projeto, enviar, recarregar) e "reinicio" (app reaberto com um pendente não enviado).
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join, normalize } from 'node:path'
import { BASE_PROJECT_FOLDER, createCdp, createInvoke, selectBaseProject, sleep, waitUntil } from './cdp-comum.mjs'
import { createKit, sameJson } from './apoio-fases.mjs'
import { createComposer, INPUT_EL } from './composer-comum.mjs'
import { STORE } from './store-acessor.mjs'
import {
  ATTACHMENT_LIMIT_BYTES,
  ATTACHMENTS_FOOTER,
  ATTACHMENTS_HEADER,
  ATTACHMENTS_PER_MESSAGE,
  chipsInfo,
  createProject,
  FOREIGN_PROJECT_FOLDER,
  FOREIGN_PROJECT_NAME,
  NOTICE_OTHER_PROJECT,
  NOTICE_TOO_MANY,
  pasteFiles,
  sentChipNames,
  switchProject,
  waitChips,
  waitFeed,
  waitNewRequest,
  feedLines,
  userBubbleTexts,
} from './anexos-comum.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const FIRST_PHASE = 'anexar'
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-anexos'
const DATA_DIR = process.env.PERSIST_DATA_DIR ?? ''
const FAKE_DIR = join(OUT_DIR, 'fake')
const FAKE_LOG_PATH = join(FAKE_DIR, 'fake-log.jsonl')
const ATTACHMENTS_ROOT = join(DATA_DIR, 'attachments')
const STATE_PATH = join(OUT_DIR, 'estado-anexos.json')
const DRAFT = 'Descreva os anexos'
const PNG_NAME = 'codigo.png'
const TXT_NAME = 'nota é.txt'
const TXT_CONTENT = 'Frase de teste: abacaxi azul.'
const LIMIT_NAME = 'limite.bin'
const TOO_BIG_NAME = 'grande.bin'
const SOLO_NAME = 'solo.txt'
const PENDING_NAME = 'pendente.txt'
const LOTE_NAMES = Array.from({ length: 8 }, (_, index) => `lote-0${index + 1}.txt`)
const EXTRA_NAME = 'excedente.txt'
const ERROR_TOO_LARGE = `O arquivo "${TOO_BIG_NAME}" tem 20,0 MB e passa do limite de 20 MB por anexo.`
const BLOCK_LINE_RE = /^- (.+) \((imagem|PDF|arquivo), ([^)]+)\): (.+)$/
const UI_TIMEOUT_MS = 8000
const RELOAD_SETTLE_MS = 1500
const SETTLE_MS = 400
const LABELS = { png: 'imagem', txt: 'arquivo', bin: 'arquivo', pdf: 'PDF' }

const kit = createKit({
  identifier: process.env.IDENTIFIER ?? 'com.vokia.desktop.e2eanexos',
  dataDir: DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-anexos.md',
  title: 'E2E de anexos com CLI falsa',
  scriptName: 'anexos.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/anexos-rodar.sh',
})
const { check } = kit

const folderOf = (projectId, id) => join(ATTACHMENTS_ROOT, String(projectId), id)
const names = (chips) => chips.map((chip) => chip.name)
const sameSet = (left, right) => sameJson([...left].sort(), [...right].sort())
const normalizePath = (path) => normalize(path).replaceAll('\\', '/').toLowerCase()

function readFakeLog() {
  if (!existsSync(FAKE_LOG_PATH)) return []
  return readFileSync(FAKE_LOG_PATH, 'utf8')
    .split('\n')
    .filter(Boolean)
    .map((line) => JSON.parse(line))
}

// Só chamadas do agente (com --add-dir): o interpretador de tarefa também recebe o texto, sem anexos.
// A primeira com o texto é a chamada direta do pedido; as seguintes trazem a "Conversa recente" com ele.
const logEntryWith = (text) =>
  readFakeLog().find((entry) => typeof entry.message === 'string' && entry.message.includes(text) && entry.argv?.includes('--add-dir'))

// Lê as linhas do bloco "Anexos do usuário:" do pedido: devolve { lines, items } com os itens já separados em campos.
// Usa o último cabeçalho (a linha pode vir prefixada por "Instrução: Pedido do usuário: "): antes do pedido atual,
// a CLI recebe a "Conversa recente" com blocos de envios anteriores.
function parseBlock(message) {
  const lines = message.split('\n')
  const start = lines.findLastIndex((line) => line.endsWith(ATTACHMENTS_HEADER))
  const end = lines.indexOf(ATTACHMENTS_FOOTER, start)
  if (start === -1 || end === -1) return { items: [], footerClosesBlock: false }
  return {
    items: lines.slice(start + 1, end).map((line) => BLOCK_LINE_RE.exec(line)),
    footerClosesBlock: end > start,
  }
}

// Grupos da BLOCK_LINE_RE: 1 nome, 2 rótulo do tipo, 4 caminho.
function checkBlock(label, message, expectedNames) {
  const block = parseBlock(message)
  const items = block.items.filter(Boolean)
  const expectedLabels = expectedNames.map((name) => LABELS[name.split('.').at(-1)])
  check(`${label} bloco com uma linha por anexo, na ordem enviada`, items.length === expectedNames.length && sameJson(items.map((item) => item[1]), expectedNames), items.map((item) => item[1]))
  check(`${label} rótulos de tipo conferem (imagem, arquivo)`, sameJson(items.map((item) => item[2]), expectedLabels), items.map((item) => item[2]))
  check(`${label} cada caminho é absoluto e existe no disco`, items.length > 0 && items.every((item) => existsSync(item[4])), items.map((item) => item[4]))
  check(`${label} o rodapé fecha o bloco exatamente`, block.footerClosesBlock && block.items.length === items.length)
  return { block, items }
}

async function runAnexar(cdp) {
  const { evaluate } = cdp
  const invoke = createInvoke(evaluate)
  const composer = createComposer(cdp)
  const project = await selectBaseProject(evaluate)
  await composer.installRequestLog()
  await composer.focus()

  // A1: colagem de imagem e texto.
  await pasteFiles(evaluate, [{ name: PNG_NAME, png: 'TESTE' }, { name: TXT_NAME, text: TXT_CONTENT }])
  const twoChips = await waitChips(evaluate, 2)
  check('A1 imagem e texto colados viram dois chips com o nome original', twoChips !== null && sameJson(names(await chipsInfo(evaluate)), [PNG_NAME, TXT_NAME]), await chipsInfo(evaluate))

  // A2: acima do limite de 20 MB gera erro visível e não vira chip.
  await pasteFiles(evaluate, [{ name: TOO_BIG_NAME, size: ATTACHMENT_LIMIT_BYTES + 1 }])
  const tooLarge = await waitFeed(evaluate, ERROR_TOO_LARGE)
  check('A2 arquivo acima de 20 MB mostra o erro exato no feed', tooLarge !== null, await feedLines(evaluate))
  check('A2 arquivo acima do limite não vira chip', sameJson(names(await chipsInfo(evaluate)), [PNG_NAME, TXT_NAME]))

  // A3: exatamente 20 MB passa (o limite é "maior que"); depois o × remove e apaga a pasta.
  await pasteFiles(evaluate, [{ name: LIMIT_NAME, size: ATTACHMENT_LIMIT_BYTES }])
  const limitChips = await waitChips(evaluate, 3)
  const limitChip = (await chipsInfo(evaluate)).find((chip) => chip.name === LIMIT_NAME)
  check('A3 arquivo de exatamente 20 MB é aceito', limitChips !== null && limitChip !== undefined)
  await cdp.clickElement(`document.querySelector('button[aria-label="Remover ${LIMIT_NAME}"]')`)
  const removed = await waitChips(evaluate, 2)
  const removedFolder = await waitUntil(() => (!existsSync(folderOf(project.id, limitChip.id)) ? true : null), UI_TIMEOUT_MS)
  check('A3 remover o chip apaga a pasta do anexo no disco', removed !== null && removedFolder !== null)

  // A4: quantidade. Dez aceitos; o décimo primeiro vira aviso e não entra.
  await pasteFiles(evaluate, LOTE_NAMES.slice(0, 8).map((name) => ({ name, text: `conteúdo de ${name}` })))
  const ten = await waitChips(evaluate, ATTACHMENTS_PER_MESSAGE)
  check(`A4 ${ATTACHMENTS_PER_MESSAGE} anexos são aceitos no mesmo pedido`, ten !== null)
  const lote08 = (await chipsInfo(evaluate)).find((chip) => chip.name === LOTE_NAMES[7])
  await cdp.clickElement(`document.querySelector('button[aria-label="Remover ${LOTE_NAMES[7]}"]')`)
  await waitChips(evaluate, ATTACHMENTS_PER_MESSAGE - 1)
  const loteFolderGone = await waitUntil(() => (!existsSync(folderOf(project.id, lote08.id)) ? true : null), UI_TIMEOUT_MS)
  check('A4 remover um dos dez apaga a pasta dele', loteFolderGone !== null)
  await pasteFiles(evaluate, [{ name: 'lote-09.txt', text: 'conteúdo de lote-09' }])
  await waitChips(evaluate, ATTACHMENTS_PER_MESSAGE)
  await pasteFiles(evaluate, [{ name: EXTRA_NAME, text: 'conteúdo extra' }])
  const tooMany = await waitFeed(evaluate, NOTICE_TOO_MANY)
  check('A4 o décimo primeiro anexo mostra o aviso exato e não entra', tooMany !== null && (await chipsInfo(evaluate)).length === ATTACHMENTS_PER_MESSAGE && !names(await chipsInfo(evaluate)).includes(EXTRA_NAME))

  // A5: anexo de outro projeto é recusado no front (com rascunho preservado) e no backend.
  const foreign = await createProject(evaluate, { name: FOREIGN_PROJECT_NAME, folder: FOREIGN_PROJECT_FOLDER })
  await switchProject(evaluate, foreign)
  const baseChips = await chipsInfo(evaluate)
  const beforeForeign = (await composer.sentRequests()).length
  await composer.focus()
  await composer.clear()
  await composer.type(DRAFT)
  await composer.press('Enter')
  const refused = await waitFeed(evaluate, NOTICE_OTHER_PROJECT)
  check('A5 enviar anexo para outro projeto mostra o aviso exato', refused !== null)
  check('A5 nenhum pedido sai na recusa do front', (await composer.sentRequests()).length === beforeForeign)
  check('A5 o rascunho e os dez chips permanecem após a recusa', (await evaluate(`${INPUT_EL}.value`)) === DRAFT && baseChips.length === ATTACHMENTS_PER_MESSAGE && (await chipsInfo(evaluate)).length === ATTACHMENTS_PER_MESSAGE)
  const foreignSend = await invoke('send_request', { text: 'x', to: 'ember', projectId: foreign.id, attachments: baseChips.map((chip) => chip.id) })
  check('A5 o backend recusa ids de anexo de outro projeto', String(foreignSend.err).includes('não existe neste projeto'), foreignSend)
  await selectBaseProject(evaluate)
  await composer.focus()
  await composer.clear()

  // A6: envio com texto e dez anexos.
  const idsSent = baseChips.map((chip) => chip.id)
  const sent = await composer.sendText(DRAFT)
  check('A6 o pedido sai com os dez ids dos anexos', sameJson(sent.request?.attachments, idsSent), sent.request?.attachments)
  check('A6 os chips saem da barra depois do envio', (await waitChips(evaluate, 0)) !== null)
  const bubbles = await userBubbleTexts(evaluate)
  check('A6 a bolha do usuário mostra o texto e não o bloco', bubbles.some((text) => text.includes(DRAFT)) && !bubbles.some((text) => text.includes(ATTACHMENTS_HEADER)), bubbles)
  const expectedNames = [PNG_NAME, TXT_NAME, ...LOTE_NAMES.slice(0, 7), 'lote-09.txt']
  const entry = logEntryWith(DRAFT)
  checkBlock('A6 CLI recebe o bloco', entry?.message ?? '', expectedNames)
  check('A6 o bloco vem depois do texto, separado por uma linha em branco', (entry?.message ?? '').includes(`${DRAFT}\n\n${ATTACHMENTS_HEADER}\n`), entry?.message)
  const argv = entry?.argv ?? []
  const addDirAt = argv.indexOf('--add-dir')
  check('A6 --add-dir leva a pasta do projeto e depois a pasta de anexos do projeto', addDirAt !== -1 && normalizePath(argv[addDirAt + 1]) === normalizePath(BASE_PROJECT_FOLDER) && normalizePath(argv[addDirAt + 2]) === normalizePath(join(ATTACHMENTS_ROOT, String(project.id))), argv)
  const chipsInHistory = await waitUntil(async () => ((sameSet(await sentChipNames(evaluate), expectedNames)) ? true : null), UI_TIMEOUT_MS)
  check('A6 o chip aparece no histórico com o nome original', chipsInHistory !== null, await sentChipNames(evaluate))

  // A7: pedido só com anexo, sem texto.
  await pasteFiles(evaluate, [{ name: SOLO_NAME, text: 'arquivo só com anexo' }])
  await waitChips(evaluate, 1)
  const soloId = (await chipsInfo(evaluate))[0].id
  const beforeSolo = (await composer.sentRequests()).length
  await composer.focus()
  await composer.clear()
  await composer.press('Enter')
  const soloRequest = await waitNewRequest(composer, beforeSolo)
  if (soloRequest) {
    await composer.waitReply(soloRequest.to)
    await composer.waitIdle()
  }
  // O front manda o texto vazio e o backend monta só o bloco (D7).
  check('A7 pedido só com anexo sai com texto vazio e um id de anexo', soloRequest?.text === '' && soloRequest?.attachments?.length === 1, soloRequest)
  const soloEntry = logEntryWith(`- ${SOLO_NAME} (`)
  checkBlock('A7 CLI recebe só o bloco', soloEntry?.message ?? '', [SOLO_NAME])
  check('A7 o pedido à CLI começa direto pelo bloco, sem texto antes', (soloEntry?.message ?? '').includes(`Pedido do usuário: ${ATTACHMENTS_HEADER}\n`), soloEntry?.message)

  // A8: recarregar a webview; o histórico tem que trazer os chips do banco.
  const allSentNames = [...expectedNames, SOLO_NAME]
  await cdp.send('Page.reload', { ignoreCache: true })
  await sleep(RELOAD_SETTLE_MS)
  await waitUntil(async () => ((await evaluate(`document.readyState === 'complete'`)) ? true : null), UI_TIMEOUT_MS)
  await cdp.waitForAppMount()
  await selectBaseProject(evaluate)
  const history = await waitUntil(async () => {
    const shown = await sentChipNames(evaluate)
    return shown.length === allSentNames.length ? shown : null
  }, UI_TIMEOUT_MS)
  check('A8 após recarregar, o histórico mostra os 11 chips enviados', history !== null && sameSet(history, allSentNames), history)
  const reloadedBubbles = await userBubbleTexts(evaluate)
  check('A8 após recarregar, a bolha do usuário segue sem o bloco', !reloadedBubbles.some((text) => text.includes(ATTACHMENTS_HEADER)), reloadedBubbles)
  await composer.installRequestLog()

  // A9: pendente não enviado, para a fase de reinício apagar.
  await composer.focus()
  await pasteFiles(evaluate, [{ name: PENDING_NAME, text: 'pendente sem envio' }])
  await waitChips(evaluate, 1)
  const pending = (await chipsInfo(evaluate))[0]
  check('A9 anexo pendente tem pasta no disco antes de reabrir', existsSync(folderOf(project.id, pending.id)))
  writeFileSync(STATE_PATH, JSON.stringify({ projectId: project.id, sentIds: [...idsSent, soloId], pendingId: pending.id }))
  check('A9 nenhum erro não tratado na webview', (await composer.errors()).length === 0, await composer.errors())
}

async function runReinicio(cdp) {
  const { evaluate } = cdp
  const invoke = createInvoke(evaluate)
  const state = JSON.parse(readFileSync(STATE_PATH, 'utf8'))
  const purged = await waitUntil(() => (!existsSync(folderOf(state.projectId, state.pendingId)) ? true : null), UI_TIMEOUT_MS)
  check('B1 anexo pendente não enviado some ao reabrir o app', purged !== null)
  check('B2 anexos enviados continuam no disco depois de reabrir', state.sentIds.every((id) => existsSync(folderOf(state.projectId, id))))
  await selectBaseProject(evaluate)
  const history = await waitUntil(async () => {
    const shown = await sentChipNames(evaluate)
    return shown.length === state.sentIds.length ? shown : null
  }, UI_TIMEOUT_MS)
  check('B3 o histórico mostra os 11 chips enviados depois de reabrir', history !== null, history)
  const cleared = await invoke('clear_conversation', { projectId: state.projectId })
  check('B4 limpar conversa responde sem erro', cleared.err === undefined, cleared.err)
  const clearedFolder = await waitUntil(() => (!existsSync(join(ATTACHMENTS_ROOT, String(state.projectId))) ? true : null), UI_TIMEOUT_MS)
  check('B4 limpar conversa apaga a pasta de anexos do projeto', clearedFolder !== null)
}

async function main() {
  if (MODE === 'report') return kit.report()
  if (MODE === 'restore' || MODE === 'post') return
  if (MODE === 'pre') {
    if (PHASE === FIRST_PHASE) {
      kit.resetDataDir()
      writeFileSync(FAKE_LOG_PATH, '')
    }
    mkdirSync(FAKE_DIR, { recursive: true })
    return
  }
  const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
  await cdp.connect()
  try {
    await cdp.waitForAppMount()
    await sleep(SETTLE_MS * 2)
    if (PHASE === FIRST_PHASE) await runAnexar(cdp)
    else await runReinicio(cdp)
  } finally {
    cdp.close()
  }
}

main().catch((error) => {
  check(`erro de execução na fase ${PHASE}`, false, String(error.stack ?? error))
  process.exitCode = 1
})
