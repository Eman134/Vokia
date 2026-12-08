// Apoio dos E2E de anexos: colar arquivos gerados na webview, ler chips e feed, trocar de projeto.
import { mkdirSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createInvoke, RELOAD_PROJECTS_JS, waitUntil } from './cdp-comum.mjs'
import { INPUT_EL } from './composer-comum.mjs'
import { STORE } from './store-acessor.mjs'

export const ATTACHMENT_LIMIT_BYTES = 20 * 1024 * 1024
export const ATTACHMENTS_PER_MESSAGE = 10
export const ATTACHMENTS_HEADER = 'Anexos do usuário:'
export const ATTACHMENTS_FOOTER = 'Leia um anexo com a ferramenta Read só quando ele for necessário. Ao delegar, inclua no pedido o caminho dos anexos de que o outro agente precisar.'
export const NOTICE_OTHER_PROJECT = 'Os anexos são de outro projeto. Selecione o projeto deles para enviar.'
export const NOTICE_TOO_MANY = `Máximo de ${ATTACHMENTS_PER_MESSAGE} anexos por mensagem.`
export const FOREIGN_PROJECT_NAME = 'Projeto outro E2E'
export const FOREIGN_PROJECT_FOLDER = join(tmpdir(), 'vokia-e2e-projeto-outro')

const UI_TIMEOUT_MS = 8000
const SEND_TIMEOUT_MS = 8000
const SWITCH_TIMEOUT_MS = 15000
const CHIPS_JS = `[...document.querySelectorAll('li[data-attachment]')]`
const SAVING_JS = `document.body.innerText.includes('Anexando…')`
const FEED_LINES_JS = `${STORE('feed')}.feed.map((entry) => Object.values(entry).map(String).join(' | '))`

async function makeFile(spec) {
  if (spec.png) {
    const canvas = document.createElement('canvas')
    canvas.width = 640
    canvas.height = 240
    const ctx = canvas.getContext('2d')
    ctx.fillStyle = '#ffffff'
    ctx.fillRect(0, 0, 640, 240)
    ctx.fillStyle = '#000000'
    ctx.font = '120px sans-serif'
    ctx.fillText(spec.png, 24, 170)
    const blob = await new Promise((resolve) => canvas.toBlob(resolve, 'image/png'))
    return new File([blob], spec.name, { type: 'image/png' })
  }
  if (spec.size) return new File([new Uint8Array(spec.size)], spec.name, { type: 'application/octet-stream' })
  return new File([spec.text], spec.name, { type: 'text/plain' })
}

// Os arquivos são montados dentro da webview: bytes grandes não viajam pelo CDP.
export async function pasteFiles(evaluate, specs) {
  await evaluate(`(async () => {
    const makeFile = ${makeFile.toString()}
    const transfer = new DataTransfer()
    for (const spec of ${JSON.stringify(specs)}) transfer.items.add(await makeFile(spec))
    ${INPUT_EL}.dispatchEvent(new ClipboardEvent('paste', { clipboardData: transfer, bubbles: true, cancelable: true }))
  })()`)
}

export const chipsInfo = (evaluate) =>
  evaluate(`${CHIPS_JS}.map((chip) => ({ id: chip.getAttribute('data-attachment'), name: chip.querySelector('span').textContent }))`)

export const waitChips = (evaluate, count) =>
  waitUntil(async () => ((await evaluate(`${CHIPS_JS}.length === ${count} && !${SAVING_JS}`)) ? true : null), UI_TIMEOUT_MS)

export const feedLines = (evaluate) => evaluate(FEED_LINES_JS)

export const waitFeed = (evaluate, text) =>
  waitUntil(async () => ((await feedLines(evaluate)).some((line) => line.includes(text)) ? true : null), UI_TIMEOUT_MS)

// Só as bolhas do usuário: o agente pode repetir o cabeçalho na resposta.
export const userBubbleTexts = (evaluate) => evaluate(`[...document.querySelectorAll('div.ml-auto')].map((bubble) => bubble.innerText)`)

export const sentChipNames = (evaluate) =>
  evaluate(`[...document.querySelectorAll('[data-attachment-name]')].map((chip) => chip.getAttribute('data-attachment-name'))`)

export const waitNewRequest = (composer, before) =>
  waitUntil(async () => {
    const sent = await composer.sentRequests()
    return sent.length > before ? sent.at(-1) : null
  }, SEND_TIMEOUT_MS)

export async function switchProject(evaluate, project) {
  const selected = await createInvoke(evaluate)('select_project', { id: project.id })
  if (selected.err !== undefined) throw new Error(`select_project falhou: ${JSON.stringify(selected.err)}`)
  const switched = await waitUntil(async () => {
    await evaluate(RELOAD_PROJECTS_JS)
    return evaluate(`${STORE('projects')}.projects.some((item) => item.id === ${project.id} && item.selected)`)
  }, SWITCH_TIMEOUT_MS)
  if (switched === null) throw new Error(`a store não enxergou o projeto ${project.id} selecionado`)
}

export async function createProject(evaluate, { name, folder }) {
  mkdirSync(folder, { recursive: true })
  const input = { name, symbol: 'folder', description: '', origin: { kind: 'folder', path: folder } }
  const created = await createInvoke(evaluate)('create_project', { input })
  if (created.err !== undefined) throw new Error(`create_project falhou: ${JSON.stringify(created.err)}`)
  return created.ok
}
