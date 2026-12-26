// Roteiro B dos anexos com o Claude real (custo da assinatura). Uso via anexos-real-rodar.sh: node e2e/anexos-real.cdp.mjs <pre|run|post|report|restore> <fase>
// Prova que o agente LÊ o anexo com a ferramenta Read no caminho do bloco e usa o conteúdo na resposta.
// O código e a frase são sorteados aqui e não entram no texto do pedido: só a leitura do arquivo os revela.
import { randomInt } from 'node:crypto'
import { existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from 'node:fs'
import { join, normalize } from 'node:path'
import { createCdp, selectBaseProject, sleep, waitUntil } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { createComposer } from './composer-comum.mjs'
import { STORE } from './store-acessor.mjs'
import { ATTACHMENTS_HEADER, chipsInfo, pasteFiles, waitChips } from './anexos-comum.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-anexos-real'
const DATA_DIR = process.env.PERSIST_DATA_DIR ?? ''
const FAKE_DIR = join(OUT_DIR, 'fake')
const STREAM_PATH = join(FAKE_DIR, 'real-stream.jsonl')
const UI_TIMEOUT_MS = 8000
const POLL_MS = 500
const TURN_TIMEOUT_MS = 300000
const SEND_TIMEOUT_MS = 8000
const SETTLE_MS = 400
const IMAGE_NAME = 'codigo escrito.png'
const TEXT_NAME = 'nota é.txt'
const CODE = `VK-${randomInt(1000, 10000)}`
const PHRASE = `Abacaxi ${randomInt(1000, 10000)} azul`
const QUESTION_CODE = 'Qual é o código escrito na imagem anexada? Responda só com o código.'
const QUESTION_PHRASE = 'Qual é a frase do arquivo anexado? Responda só com a frase.'

const kit = createKit({
  identifier: process.env.IDENTIFIER ?? 'com.vokia.desktop.e2eanexosreal',
  dataDir: DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-anexos-real.md',
  title: 'E2E de anexos com o Claude real',
  scriptName: 'anexos-real.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/anexos-real-rodar.sh',
})
const { check } = kit

const normalizePath = (path) => normalize(path).replaceAll('\\', '/').toLowerCase()
const streamSize = () => (existsSync(STREAM_PATH) ? statSync(STREAM_PATH).size : 0)

// Eventos do stream gravado depois do offset: só o turno que acabou de rodar.
function streamSince(offset) {
  if (!existsSync(STREAM_PATH)) return []
  return readFileSync(STREAM_PATH)
    .subarray(offset)
    .toString('utf8')
    .split('\n')
    .filter(Boolean)
    .map((line) => JSON.parse(line))
}

const contentOf = (event) => (Array.isArray(event.message?.content) ? event.message.content : [])

// O bloco é montado no backend, então o caminho esperado sai da pasta do anexo; o Read do agente tem que bater com ele.
const expectedPath = (projectId, attachmentId, name) => join(DATA_DIR, 'attachments', String(projectId), attachmentId, name)

function summarizeTurn(events, path) {
  const reads = events.filter((event) => event.type === 'assistant').flatMap((event) => contentOf(event).filter((block) => block.type === 'tool_use' && block.name === 'Read'))
  const readsOnPath = path === null ? [] : reads.filter((block) => normalizePath(block.input?.file_path ?? '') === normalizePath(path))
  const readIds = new Set(readsOnPath.map((block) => block.id))
  const readErrors = events.filter((event) => event.type === 'user').flatMap((event) => contentOf(event).filter((block) => block.type === 'tool_result' && readIds.has(block.tool_use_id) && block.is_error))
  const results = events.filter((event) => event.type === 'result')
  const denials = results.flatMap((result) => result.permission_denials ?? [])
  const final = results.at(-1)
  return { reads: readsOnPath.length, readErrors: readErrors.length, denials, answer: final?.result ?? '', usage: final?.usage ?? null, resultCount: results.length }
}

async function askAndWait(cdp, composer, text) {
  const { evaluate } = cdp
  const before = (await composer.sentRequests()).length
  const offset = streamSize()
  await composer.focus()
  await composer.clear()
  await composer.type(text)
  await composer.press('Enter')
  const request = await waitUntil(async () => {
    const sent = await composer.sentRequests()
    return sent.length > before ? sent.at(-1) : null
  }, SEND_TIMEOUT_MS)
  if (!request) throw new Error('o pedido não saiu para o send_request')
  const busy = () => evaluate(`Object.values(${STORE('team')}.states).some((state) => state !== 'idle')`)
  const permissionsPending = () => evaluate(`${STORE('team')}.permissions.length`)
  const deadline = Date.now() + TURN_TIMEOUT_MS
  let started = false
  let asked = 0
  for (;;) {
    const working = await busy()
    started ||= working
    asked = Math.max(asked, await permissionsPending())
    // Pedido de permissão pendente: o turno trava até decidir. Para o roteiro aqui, sem responder.
    if (asked > 0 || (started && !working)) break
    if (Date.now() > deadline) throw new Error(`o turno real passou de ${TURN_TIMEOUT_MS} ms`)
    await sleep(POLL_MS)
  }
  await sleep(SETTLE_MS)
  return { request, events: streamSince(offset), permissionsPending: asked }
}

async function runReal(cdp) {
  const { evaluate } = cdp
  const composer = createComposer(cdp)
  const project = await selectBaseProject(evaluate)
  await composer.installRequestLog()
  await composer.focus()
  const projectRow = kit.readDb(`SELECT * FROM projects WHERE id = ${project.id}`)[0] ?? {}
  const permissionColumns = Object.entries(projectRow).filter(([column]) => /perm|nivel|level|access/i.test(column))

  await pasteFiles(evaluate, [{ name: IMAGE_NAME, png: CODE }])
  check('0 imagem colada vira chip antes do envio', (await waitChips(evaluate, 1)) !== null)
  const imageChip = (await chipsInfo(evaluate))[0]
  const imagePath = expectedPath(project.id, imageChip.id, IMAGE_NAME)

  const first = await askAndWait(cdp, composer, QUESTION_CODE)
  const firstTurn = summarizeTurn(first.events, imagePath)
  check('B1 o caminho do anexo existe no disco', existsSync(imagePath), imagePath)
  check('B1 o texto do pedido não traz o código sorteado', !first.request.text.includes(CODE))
  check('B1 o pedido do front vai sem texto do bloco (o backend monta o bloco)', !first.request.text.includes(ATTACHMENTS_HEADER))
  check('B1 o agente usou Read no caminho do anexo', firstTurn.reads > 0, firstTurn.reads)
  check('B1 sem pedido de permissão: nenhuma negação no stream e nenhum pedido pendente na UI', firstTurn.denials.length === 0 && first.permissionsPending === 0 && firstTurn.readErrors === 0, { denials: firstTurn.denials, pendentes: first.permissionsPending, erros: firstTurn.readErrors })
  check('B1 a resposta contém o código lido da imagem', firstTurn.answer.includes(CODE), firstTurn.answer)

  const r1Stopped = firstTurn.denials.length > 0 || first.permissionsPending > 0 || firstTurn.readErrors > 0
  kit.check('R1 Read fora da pasta do projeto não pediu permissão', !r1Stopped, { denials: firstTurn.denials, pendentes: first.permissionsPending })
  if (r1Stopped) {
    writeNotes({ turns: [{ question: 'código', ...firstTurn, permissionsPending: first.permissionsPending }], stopped: true, project: permissionColumns })
    return
  }

  await pasteFiles(evaluate, [{ name: TEXT_NAME, text: PHRASE }])
  check('B2 arquivo de texto colado vira chip antes do envio', (await waitChips(evaluate, 1)) !== null)
  const textChip = (await chipsInfo(evaluate))[0]
  const textPath = expectedPath(project.id, textChip.id, TEXT_NAME)
  const second = await askAndWait(cdp, composer, QUESTION_PHRASE)
  const secondTurn = summarizeTurn(second.events, textPath)
  check('B2 o caminho do arquivo com espaço e acento existe no disco', existsSync(textPath) && textPath.includes(' ') && textPath.includes('é'), textPath)
  check('B2 o agente usou Read no caminho do arquivo de texto', secondTurn.reads > 0, secondTurn.reads)
  check('B2 sem pedido de permissão nesse turno', secondTurn.denials.length === 0 && second.permissionsPending === 0 && secondTurn.readErrors === 0, { denials: secondTurn.denials, pendentes: second.permissionsPending })
  check('B2 a resposta contém a frase lida do arquivo', secondTurn.answer.includes(PHRASE), secondTurn.answer)
  check('B2 os chips saíram da barra depois do envio', (await waitChips(evaluate, 0)) !== null)
  writeNotes({ turns: [{ question: 'código', ...firstTurn }, { question: 'frase', ...secondTurn }], stopped: false, project: permissionColumns })
}

// Notas com o que o roteiro precisa mostrar: custo e leitura de cada turno, sem o texto completo das respostas.
function writeNotes({ turns, stopped, project }) {
  const lines = [
    '## Rodada real',
    '',
    `- Veredito de R1: ${stopped ? 'BLOQUEADO (pedido de permissão no Read; roteiro parado, sem alterar --allowedTools)' : 'sem pedido de permissão'}`,
    `- Colunas de permissão do projeto (registro): ${JSON.stringify(project.map(([column, value]) => [column, value]))}`,
  ]
  for (const turn of turns) {
    lines.push(`- Turno "${turn.question}": Read no anexo ${turn.reads}; erros de Read ${turn.readErrors}; negações ${JSON.stringify(turn.denials)}; resultados ${turn.resultCount}; usage ${JSON.stringify(turn.usage)}`)
  }
  lines.push('')
  writeFileSync(join(OUT_DIR, 'notas-finais.md'), lines.join('\n'))
}

async function main() {
  if (MODE === 'report') return kit.report()
  if (MODE === 'restore' || MODE === 'post') return
  if (MODE === 'pre') {
    kit.resetDataDir()
    mkdirSync(FAKE_DIR, { recursive: true })
    writeFileSync(STREAM_PATH, '')
    return
  }
  const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
  await cdp.connect()
  try {
    await cdp.waitForAppMount()
    await sleep(SETTLE_MS * 2)
    await runReal(cdp)
  } finally {
    cdp.close()
  }
}

main().catch((error) => {
  check(`erro de execução na fase ${PHASE}`, false, String(error.stack ?? error))
  process.exitCode = 1
})
