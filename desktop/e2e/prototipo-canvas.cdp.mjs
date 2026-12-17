// E2E do canvas de protótipo. Uso (via prototipo-canvas-rodar.sh): node e2e/prototipo-canvas.cdp.mjs
// App Tauri real: protótipo com duas telas ligadas por data-go-to, revisão nova aplicada sem recarregar o frame,
// cursor do agente, comentário fixado, camadas, inspeção pela janela, histórico com comparação e exportação.
// A gravação "do agente" é real: prototype_edit_layers com autor de agente faz o backend emitir prototype-changed.
import { rmSync } from 'node:fs'
import { dismissCornerOverlays, waitUntil } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'
import { createGitRepo, selectFolderProject } from './projeto-git-comum.mjs'

const OUT_DIR = process.env.OUT_DIR
const SETTLE_MS = 600
const LOAD_TIMEOUT_MS = 12000
const PROJECT_NAME = 'Protótipo E2E'
const TITLE = 'Fluxo de login'
const AGENT = 'argo'
const AGENT_TOKENS = { radius: 14, gap: 14, theme: 'light', font: 'serif' }
const GLOBALS_JS = `document.querySelector('#app').__vue_app__.config.globalProperties`
const I18N_JS = `${GLOBALS_JS}.$i18n`
const STORE_JS = (id) => `${GLOBALS_JS}.$pinia._s.get('${id}')`
const TESTID = (id) => `document.querySelector('[data-testid=${id}]')`
const COUNT = (id) => `document.querySelectorAll('[data-testid=${id}]').length`
const ENTRIES = `[...document.querySelectorAll('[data-testid^=artifacts-group-] button[aria-label]:not([aria-expanded])')]`
const FRAME_IFRAME = (frameId) => `document.querySelector('[data-frame-id=${frameId}] iframe')`

const page = (heading, extra = '') => `<!DOCTYPE html><html><head><meta charset="UTF-8"><style>body{font-family:var(--p-font);padding:24px}</style></head><body>
<main><h1 id="titulo">${heading}</h1><button id="entrar" data-go-to="frame-home">Entrar</button>${extra}</main></body></html>`

const run = createVisualRun({
  outDir: OUT_DIR,
  resultPath: 'e2e/RESULTADO-prototipo-canvas.md',
  title: 'Canvas de protótipo · ao vivo, cursor, fluxo, comentários, camadas, inspeção e histórico',
  scriptName: 'prototipo-canvas.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/prototipo-canvas-rodar.sh',
})
const { cdp, check, info, navigate, viewport, screenshot, sleep } = run
const { evaluate, invoke, send, clickElement } = cdp
const exists = (js) => evaluate(`Boolean(${js})`)
// A barra de ações muda de largura quando o composer expande: clique pelo elemento, não por coordenada.
const press = (testId) => evaluate(`${TESTID(testId)}.click()`)
let projectId = 0
let docId = ''

async function mustInvoke(cmd, args) {
  const result = await invoke(cmd, args)
  if (result.err !== undefined) throw new Error(`${cmd} falhou: ${JSON.stringify(result.err)}`)
  return result.ok
}

const putFrame = (frameId, title, html) => mustInvoke('prototype_put_frame', { projectId, id: docId, frameId, title, width: 480, height: 360, device: 'custom', html })

const agentWrite = (frameId) =>
  mustInvoke('prototype_edit_layers', { projectId, id: docId, frameId, operations: [{ op: 'set_tokens', tokens: AGENT_TOKENS }], author: AGENT })

// prototype_inspect_frame só existe pelo MCP; o pedido entra no mesmo registro de eventos que o app usa (módulo do Vite em dev).
const dispatchToFront = (payload) =>
  evaluate(`import('/src/features/team/eventRegistry.ts').then((m) => m.dispatchVokiaEvent(${JSON.stringify(payload)}))`)

async function openPrototype() {
  const created = await mustInvoke('create_artifact', { projectId, document: { kind: 'prototipo', title: TITLE } })
  docId = created.id
  const frames = JSON.parse(created.body).frames
  await putFrame(frames[0].id, 'Login', page('Bem-vindo'))
  await putFrame('frame-home', 'Home', page('Início', '<p id="frase">Painel</p>'))
  await navigate('canvas')
  await waitUntil(async () => (await evaluate(`${ENTRIES}.length`)) > 0, LOAD_TIMEOUT_MS)
  await clickElement(`${ENTRIES}.find((b) => b.getAttribute('aria-label').includes(${JSON.stringify(TITLE)}))`)
  const opened = await waitUntil(async () => (await evaluate(COUNT('prototype-html-frame'))) === 2, LOAD_TIMEOUT_MS)
  check('o protótipo abre com as duas telas no canvas', opened)
  return frames[0].id
}

async function checkFlowArrow() {
  const drawn = await waitUntil(() => exists(`document.querySelector('[data-testid=prototype-canvas-view] svg path[marker-end]')`), LOAD_TIMEOUT_MS)
  check('o data-go-to entre telas vira uma seta de fluxo', drawn)
}

async function checkLiveRevision(loginId) {
  const srcdocBefore = await evaluate(`${FRAME_IFRAME(loginId)}.srcdoc`)
  await putFrame(loginId, 'Login', page('Olá de novo'))
  await agentWrite(loginId)
  const cursor = await waitUntil(() => exists(TESTID('prototype-agent-cursor')), LOAD_TIMEOUT_MS)
  check('a gravação do agente mostra o cursor dele no frame', cursor)
  await press('prototype-panel-layers')
  const outlined = await waitUntil(() => evaluate(`${TESTID('prototype-layers-panel')}?.innerText.includes('Olá de novo') ?? false`), LOAD_TIMEOUT_MS)
  const srcdocAfter = await evaluate(`${FRAME_IFRAME(loginId)}.srcdoc`)
  check('a revisão nova entra no DOM vivo sem recarregar o frame', outlined && srcdocAfter === srcdocBefore, { outlined })
  await screenshot('prototipo-cursor-camadas')
  await press('prototype-panel-layers')
  const gone = await waitUntil(async () => !(await exists(TESTID('prototype-agent-cursor'))), 15000)
  check('o cursor some depois que o agente para de escrever', gone)
}

async function checkComment(loginId) {
  await mustInvoke('prototype_comment', { projectId, id: docId, action: 'add', frameId: loginId, selector: '#entrar', text: 'Botão maior' })
  const pinned = await waitUntil(() => exists(TESTID('prototype-comment-pin')), LOAD_TIMEOUT_MS)
  check('o comentário aparece como pino no elemento', pinned)
  await clickElement(TESTID('prototype-comment-pin'))
  await sleep(SETTLE_MS)
  check('o pino abre o texto do comentário', await evaluate(`document.body.innerText.includes('Botão maior')`))
  await screenshot('prototipo-comentario')
}

// O relatório da janela vai ao backend pela IPC do Tauri (fetch em ipc.localhost): o CDP lê o corpo e deixa seguir.
async function captureSubmission(trigger) {
  let report = null
  cdp.on('Fetch.requestPaused', async ({ requestId, request }) => {
    try {
      if (request.postData) report = JSON.parse(request.postData).report ?? null
    } finally {
      await send('Fetch.continueRequest', { requestId })
    }
  })
  await send('Fetch.enable', { patterns: [{ urlPattern: '*prototype_submit_inspection*', requestStage: 'Request' }] })
  try {
    await trigger()
    await waitUntil(() => report !== null, 25000)
  } finally {
    await send('Fetch.disable')
  }
  return report
}

async function checkInspector(loginId) {
  const html = page('Inspecionar', '<div style="width:2000px">largo</div><script>throw new Error("quebrou")</script>')
  const payload = { type: 'prototype-inspect-requested', projectId, requestId: 'req-e2e', id: docId, frameId: loginId, html, tokens: {}, assets: {}, width: 480, height: 360, screenshot: true }
  const report = await captureSubmission(() => dispatchToFront(payload))
  check('a inspeção devolve o erro de runtime do frame', report?.errors?.some((e) => e.includes('quebrou')), report?.errors)
  check('a inspeção detecta rolagem horizontal', report?.layout?.overflowX === true, report?.layout)
  check('a inspeção devolve uma captura PNG', String(report?.screenshotPng ?? '').startsWith('data:image/png'), report?.screenshotError ?? Object.keys(report ?? {}))
}

async function checkHistory(loginId) {
  await press('prototype-panel-history')
  const listed = await waitUntil(() => exists(`${TESTID('prototype-history-panel')}?.querySelector('li button')`), LOAD_TIMEOUT_MS)
  check('o histórico lista as versões do protótipo', listed)
  await evaluate(`${TESTID('prototype-history-panel')}.querySelector('li button').click()`)
  const compared = await waitUntil(() => exists(TESTID('prototype-compare-pane')), LOAD_TIMEOUT_MS)
  check('comparar mostra a versão anterior acima do estado atual', compared)
  const pinFollows = await waitUntil(() => evaluate(`(() => {
    const pin = ${TESTID('prototype-comment-pin')}.getBoundingClientRect()
    const frame = ${FRAME_IFRAME(loginId)}.getBoundingClientRect()
    return pin.top >= frame.top - pin.height && pin.top <= frame.bottom
  })()`), LOAD_TIMEOUT_MS)
  check('o pino acompanha a tela atual quando a comparação a desloca', pinFollows)
  await screenshot('prototipo-historico')
  check('o histórico oferece desfazer o turno do agente', await exists(TESTID('prototype-undo-turn')))
  await press('prototype-undo-turn')
  const undone = await waitUntil(async () => {
    const body = await mustInvoke('get_artifact', { projectId, id: docId }).catch(() => null)
    return body ? JSON.parse(body.body).tokens.font !== AGENT_TOKENS.font : false
  }, LOAD_TIMEOUT_MS)
  check('desfazer o turno devolve o protótipo ao estado anterior ao agente', undone)
  await press('prototype-export')
  const exported = await waitUntil(() => evaluate(`${TESTID('prototype-status')}?.innerText.includes('prototypes') ?? false`), LOAD_TIMEOUT_MS)
  check('exportar informa a pasta gerada', exported)
}

const folder = createGitRepo('vokia-e2e-prototipo-', { 'README.md': '# e2e\n' }, {})
info('repositório', folder)
try {
  await cdp.connect()
  await cdp.waitForAppMount()
  await dismissCornerOverlays(evaluate)
  await viewport(1600, 1000)
  await evaluate(`${I18N_JS}.locale = 'pt-BR'`)
  await evaluate(`window.__errs = []; window.addEventListener('error', (e) => window.__errs.push(String(e.message))); window.addEventListener('unhandledrejection', (e) => window.__errs.push(String(e.reason)))`)
  await selectFolderProject(evaluate, { name: PROJECT_NAME, folder, storeJs: STORE_JS })
  projectId = await evaluate(`${STORE_JS('projects')}.selected.id`)
  const loginId = await openPrototype()
  await checkFlowArrow()
  await checkLiveRevision(loginId)
  await checkComment(loginId)
  await checkInspector(loginId)
  await checkHistory(loginId)
  const errors = await evaluate('window.__errs')
  check('sem exceções não tratadas no WebView', errors.length === 0, errors)
} finally {
  cdp.close()
  rmSync(folder, { recursive: true, force: true })
}
process.exit(run.report())
