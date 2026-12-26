// E2E da decisão inline na barra com conteúdo (texto, anexo, menção). Uso (via permissao-inline-conteudo-rodar.sh): node e2e/permissao-inline-conteudo.cdp.mjs <pre|run|post|report> <fake>
// O pedido de permissão entra pelo listener real do app; texto, anexo (colar arquivo) e menção são interação real no campo.
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { createCdp, sleep, waitUntil } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const CDP_PORT = process.env.PERSIST_CDP_PORT
const APP_URL_PREFIX = process.env.PERSIST_APP_URL
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-permissao-inline-conteudo'
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2e45'

const VOKIA_EVENT = 'vokia://event'
const SETTLE_MS = 300
const UI_TIMEOUT_MS = 6000
const HOVER_SETTLE_MS = 500
const CLICK_ATTEMPTS = 5
const PERMISSION_LIMIT_MS = 300000
const PROBE_AGENT = 'ember'
const COMMAND = 'git tag etiqueta-lenta'
const TYPED_TEXT = 'rascunho'
const MENTION_TEXT = '@Ember'
const PIXEL_PNG = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg=='
const PNG_NAMES = {
  inline: '01-decisao-inline-sem-conteudo.png',
  text: '02-com-texto.png',
  back: '03-barra-vazia-inline-de-volta.png',
  attachment: '04-com-anexo.png',
  mention: '05-com-mencao.png',
}

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-permissao-inline-conteudo.md',
  title: 'Barra com permissão pendente: texto, anexo e menção escondem a decisão inline',
  scriptName: 'permissao-inline-conteudo.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/permissao-inline-conteudo-rodar.sh',
})
const { check, resetDataDir } = kit

const cdp = createCdp({ port: CDP_PORT, appUrlPrefix: APP_URL_PREFIX })
const { send, evaluate, waitForAppMount } = cdp

const TEAM = STORE('team')
const INLINE = `document.querySelector('[data-testid="permission-inline"]')`
const PILL = `document.querySelector('form')`
const COMPOSER_INPUT = `document.querySelector('form input[role="combobox"]')`
const ACTIONS_BUTTON = `document.querySelector('form button[aria-label="Ações da página"]')`
const DECISIONS_COUNT = `document.querySelector('[data-testid="decisions-count"]')?.textContent.trim() ?? null`

const RUN_CALLBACK = 'window.__TAURI_INTERNALS__.runCallback'
const vokiaPayload = (payload) => JSON.stringify({ event: VOKIA_EVENT, id: 0, payload })

async function findVokiaHandler() {
  const probe = (id) => `(() => {
    const team = ${TEAM}
    const before = team.states.${PROBE_AGENT}
    ${RUN_CALLBACK}(${id}, ${vokiaPayload({ type: 'agent-state', agent: PROBE_AGENT, state: 'waiting', projectId: null })})
    const changed = team.states.${PROBE_AGENT} !== before
    team.states.${PROBE_AGENT} = before
    return changed
  })()`
  const ids = await evaluate('[...window.__TAURI_INTERNALS__.callbacks.keys()]')
  for (const id of ids) {
    if ((await evaluate(probe(id))) === true) return id
  }
  return null
}

let vokiaHandler = null
const emit = async (payload) => {
  await evaluate(`${RUN_CALLBACK}(${vokiaHandler}, ${vokiaPayload(payload)})`)
  await sleep(SETTLE_MS)
}

const permissionEvent = (id) => ({
  type: 'permission', id, projectId: null, agent: 'vexa', tool: 'Bash', detail: COMMAND,
  expiresAt: Date.now() + PERMISSION_LIMIT_MS, approvedBefore: 0,
})
const stateEvent = (agent, state) => ({ type: 'agent-state', agent, state, projectId: null })

const screenshot = async (name) => {
  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  mkdirSync(OUT_DIR, { recursive: true })
  writeFileSync(join(OUT_DIR, name), Buffer.from(data, 'base64'))
}

const feedErrors = () => evaluate(`${TEAM}.feed.filter((e) => e.type === 'error').map((e) => e.message)`)

async function hoverPill() {
  const point = await evaluate(`(() => { const box = ${PILL}.getBoundingClientRect(); return { x: box.left + 12, y: box.top + box.height / 2 } })()`)
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: point.x, y: point.y })
  await sleep(HOVER_SETTLE_MS)
}

async function leavePill() {
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 2, y: 2 })
  await sleep(HOVER_SETTLE_MS)
}

// O ponteiro sintético às vezes não expande a barra de primeira: repete até a linha de decisão existir e devolve o texto dela.
async function expandBar() {
  for (let attempt = 0; attempt < CLICK_ATTEMPTS; attempt++) {
    await hoverPill()
    const text = await waitUntil(() => evaluate(`${INLINE}?.innerText ?? null`), UI_TIMEOUT_MS / CLICK_ATTEMPTS)
    if (text !== null) return text
  }
  return null
}

async function reloadWithListener() {
  await send('Page.enable')
  await send('Page.reload')
  await sleep(SETTLE_MS * 4)
  await waitForAppMount()
  await sleep(SETTLE_MS * 6)
  vokiaHandler = await waitUntil(findVokiaHandler, UI_TIMEOUT_MS * 5)
  if (vokiaHandler === null) throw new Error('o app não registrou o listener do evento da Vokia depois do reload')
  await sleep(SETTLE_MS * 2)
}

const press = async (key, code, keyCode) => {
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key, code, windowsVirtualKeyCode: keyCode })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key, code, windowsVirtualKeyCode: keyCode })
}
const focusComposer = () => evaluate(`${COMPOSER_INPUT}?.focus()`)
const clearComposer = async () => {
  await focusComposer()
  await evaluate(`${COMPOSER_INPUT}.select()`)
  await press('Backspace', 'Backspace', 8)
  await sleep(SETTLE_MS)
}
const reexpand = async () => {
  await evaluate('document.activeElement?.blur()')
  await leavePill()
  return expandBar()
}
const state = () => evaluate(`({
  inline: ${INLINE} !== null,
  field: ${COMPOSER_INPUT} !== null && ${COMPOSER_INPUT}.getBoundingClientRect().width > 0,
  actions: ${ACTIONS_BUTTON} !== null,
  llm: document.querySelector('form [aria-label*="LLM" i], form [aria-label*="modelo" i]') !== null,
  decisions: ${DECISIONS_COUNT},
  draft: ${COMPOSER_INPUT}?.value ?? null,
})`)
const withContent = (snap) => !snap.inline && snap.field && snap.actions && snap.decisions === '1'

const RUN = {
  async fake() {
    await reloadWithListener()
    await emit(stateEvent('vexa', 'waiting'))
    await emit(permissionEvent('i1'))

    const base = await expandBar()
    let snap = await state()
    check('base: sem conteúdo, a inline aparece e esconde campo, ações e seletor de LLM', base !== null && base.includes('Permitir') && snap.inline && !snap.field && !snap.actions && !snap.llm, snap)
    check('base: botão de decisões mostra 1', snap.decisions === '1', snap.decisions)
    await screenshot(PNG_NAMES.inline)

    await focusComposer()
    await send('Input.insertText', { text: TYPED_TEXT })
    await sleep(SETTLE_MS)
    snap = await state()
    check('(1) texto: a inline some; campo e botão de ações aparecem; "1 Decisão" segue visível', withContent(snap), snap)
    await screenshot(PNG_NAMES.text)

    await clearComposer()
    const backFromText = await reexpand()
    snap = await state()
    check('(2) esvaziar o texto traz a inline de volta e esconde o campo', backFromText !== null && snap.inline && !snap.field && snap.draft === '' && snap.decisions === '1', snap)
    await screenshot(PNG_NAMES.back)

    await focusComposer()
    await evaluate(`(() => {
      const bytes = Uint8Array.from(atob('${PIXEL_PNG}'), (char) => char.charCodeAt(0))
      const data = new DataTransfer()
      data.items.add(new File([bytes], 'pixel.png', { type: 'image/png' }))
      ${COMPOSER_INPUT}.dispatchEvent(new ClipboardEvent('paste', { clipboardData: data, bubbles: true, cancelable: true }))
    })()`)
    await sleep(SETTLE_MS * 4)
    snap = await state()
    check('(1) anexo: a inline some; campo e botão de ações aparecem; "1 Decisão" segue visível', withContent(snap), snap)
    await screenshot(PNG_NAMES.attachment)
    await evaluate(`document.querySelector('form [aria-label^="Remover"]')?.click()`)
    await sleep(SETTLE_MS)
    const backFromAttachment = await reexpand()
    snap = await state()
    check('(2) remover o anexo traz a inline de volta', backFromAttachment !== null && snap.inline, snap)

    await focusComposer()
    await send('Input.insertText', { text: MENTION_TEXT })
    await sleep(SETTLE_MS)
    await press('Enter', 'Enter', 13)
    await sleep(SETTLE_MS)
    snap = await state()
    check('(1) menção confirmada: a inline some; campo e botão de ações aparecem; "1 Decisão" segue visível', withContent(snap) && snap.draft.includes('@'), snap)
    await screenshot(PNG_NAMES.mention)
    check('(3) "1 Decisão" visível nos três casos', snap.decisions === '1', snap.decisions)
    check('nenhum erro visível ao longo do roteiro', (await feedErrors()).length === 0, await feedErrors())
  },
}

async function main() {
  if (MODE === 'report') return kit.report()
  if (MODE === 'restore') return
  if (MODE === 'pre') return resetDataDir()
  if (MODE === 'post') return
  const step = RUN[PHASE]
  if (step === undefined) throw new Error(`fase desconhecida: ${PHASE}`)
  await cdp.connect()
  try {
    await waitForAppMount()
    await sleep(SETTLE_MS * 2)
    await step()
  } finally {
    cdp.close()
  }
}

main().catch((error) => {
  check(`erro de execução na fase ${MODE}`, false, String(error.stack ?? error))
  process.exitCode = 1
})
