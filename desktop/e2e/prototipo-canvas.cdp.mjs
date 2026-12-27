// E2E do canvas de protótipo. Uso (via prototipo-canvas-rodar.sh): node e2e/prototipo-canvas.cdp.mjs
// App Tauri real: protótipo com duas telas ligadas por data-go-to, revisão nova aplicada sem recarregar o frame,
// cursor do agente, comentário fixado, camadas, inspeção pela janela, histórico com comparação e exportação.
// A gravação "do agente" é real: prototype_edit_layers com autor de agente faz o backend emitir prototype-changed.
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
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
  // Login, Home e o frame de design que todo protótipo novo ganha.
  const opened = await waitUntil(async () => (await evaluate(COUNT('prototype-html-frame'))) === 3, LOAD_TIMEOUT_MS)
  check('o protótipo abre com as duas telas e o frame de design', opened)
  return frames[0].id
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
  await checkLayerInteractions()
  await press('prototype-panel-layers')
  const gone = await waitUntil(async () => !(await exists(TESTID('prototype-agent-cursor'))), 15000)
  check('o cursor some depois que o agente para de escrever', gone)
}

// Voltar sai de baixo do painel aberto; clicar numa layer vai ao elemento e abre o mesmo menu do botão direito.
async function checkLayerInteractions() {
  const clear = await evaluate(`${TESTID('artifacts-back')}.getBoundingClientRect().right <= ${TESTID('prototype-layers-panel')}.getBoundingClientRect().left`)
  check('o botão Voltar fica à esquerda do painel de layers aberto', clear)
  await evaluate(`[...${TESTID('prototype-layers-panel')}.querySelectorAll('button[title]')].find((row) => row.innerText.includes('Olá de novo')).click()`)
  const menu = await waitUntil(() => exists(TESTID('prototype-context-menu')), LOAD_TIMEOUT_MS)
  check('clicar numa layer abre o menu de opções do elemento', menu)
  await screenshot('prototipo-layer-menu')
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
  await waitUntil(async () => !(await exists(TESTID('prototype-context-menu'))), LOAD_TIMEOUT_MS)
  // Clicar na layer centraliza o elemento e tira os outros frames do lugar que os checks seguintes esperam.
  await evaluate(`${EDITOR}.actions.fitView()`)
  await sleep(SETTLE_MS)
}

async function checkComment(loginId) {
  await mustInvoke('prototype_comment', { projectId, id: docId, action: 'add', frameId: loginId, selector: '#entrar', text: 'Botão maior' })
  const pinned = await waitUntil(() => exists(TESTID('prototype-comment-pin')), LOAD_TIMEOUT_MS)
  check('o comentário aparece como pino no elemento', pinned)
  await press('prototype-comment-pin')
  await sleep(SETTLE_MS)
  check('o pino abre o texto do comentário', await evaluate(`document.body.innerText.includes('Botão maior')`))
  await screenshot('prototipo-comentario')
  await press('prototype-comment-close')
  await sleep(SETTLE_MS)
  check('o X fecha o cartão do comentário', !(await exists(TESTID('prototype-comment-close'))))
  await press('prototype-comment-pin')
  await sleep(SETTLE_MS)
  await clickAt(await centerOf(SUB_BAR))
  await sleep(SETTLE_MS)
  check('clicar fora também fecha o cartão do comentário', !(await exists(TESTID('prototype-comment-close'))))
}

// Chamadas da janela ao backend passam pela IPC do Tauri (fetch em ipc.localhost): o CDP lê os argumentos.
// `block` não deixa a chamada chegar ao backend (um pedido real acordaria o agente); `respond` responde no lugar
// dele (o seletor de pasta é um diálogo nativo que travaria o roteiro).
const IPC_OK_HEADERS = [
  { name: 'Content-Type', value: 'application/json' },
  { name: 'Tauri-Response', value: 'ok' },
  { name: 'Access-Control-Allow-Origin', value: '*' },
  { name: 'Access-Control-Expose-Headers', value: 'Tauri-Response' },
]

function settleIpc(requestId, { block, respond }) {
  if (respond !== undefined && !block) {
    const body = Buffer.from(JSON.stringify(respond)).toString('base64')
    return send('Fetch.fulfillRequest', { requestId, responseCode: 200, responseHeaders: IPC_OK_HEADERS, body })
  }
  // Bloquear responde vazio em vez de derrubar a chamada: uma falha de rede faz o Tauri trocar o IPC por postMessage,
  // e as interceptações seguintes deixariam de ver as chamadas.
  return block ? settleIpc(requestId, { respond: null }) : send('Fetch.continueRequest', { requestId })
}

async function captureIpc(command, trigger, { block = false, respond } = {}) {
  let args = null
  cdp.on('Fetch.requestPaused', async ({ requestId, request }) => {
    // O preflight de CORS segue para o backend real; só a chamada em si é capturada.
    if (request.method === 'OPTIONS') {
      await send('Fetch.continueRequest', { requestId })
      return
    }
    try {
      args = request.postData ? JSON.parse(request.postData) : {}
    } finally {
      await settleIpc(requestId, { block, respond })
    }
  })
  await send('Fetch.enable', { patterns: [{ urlPattern: `*${command}*`, requestStage: 'Request' }] })
  try {
    await trigger()
    await waitUntil(() => args !== null, 25000)
  } finally {
    await send('Fetch.disable')
  }
  return args
}

async function checkInspector(loginId) {
  const html = page('Inspecionar', '<div style="width:2000px">largo</div><script>throw new Error("quebrou")</script>')
  const payload = { type: 'prototype-inspect-requested', projectId, requestId: 'req-e2e', id: docId, frameId: loginId, html, tokens: {}, assets: {}, width: 480, height: 360, screenshot: true }
  const report = (await captureIpc('prototype_submit_inspection', () => dispatchToFront(payload)))?.report ?? null
  check('a inspeção devolve o erro de runtime do frame', report?.errors?.some((e) => e.includes('quebrou')), report?.errors)
  check('a inspeção detecta rolagem horizontal', report?.layout?.overflowX === true, report?.layout)
  check('a inspeção devolve uma captura PNG', String(report?.screenshotPng ?? '').startsWith('data:image/png'), report?.screenshotError ?? Object.keys(report ?? {}))
}

const SUB_BAR = TESTID('sub-actions-bar')
const BAR_FORM = `${SUB_BAR}.parentElement.querySelector('form')`
const BAR_INPUT = `${BAR_FORM}.querySelector('[role=combobox]')`
const STAGE = `document.querySelector('[data-testid=prototype-canvas-view] > div[style*=translate]')`
const EDITOR = STORE_JS('prototypeEditor')
const SHIFT = 8
const CTRL = 2

const mouse = (type, point, extra = {}) => send('Input.dispatchMouseEvent', { type, x: point.x, y: point.y, button: 'left', clickCount: 1, ...extra })

async function clickAt(point, extra = {}) {
  await mouse('mouseMoved', point, { button: 'none', clickCount: 0 })
  await mouse('mousePressed', point, extra)
  await mouse('mouseReleased', point, extra)
  await sleep(SETTLE_MS)
}

const HELD_BUTTONS = { left: 1, right: 2, middle: 4 }

async function dragFrom(point, delta, button = 'left', modifiers = 0) {
  const buttons = HELD_BUTTONS[button]
  await mouse('mouseMoved', point, { button: 'none', clickCount: 0 })
  await mouse('mousePressed', point, { button, modifiers })
  for (let step = 1; step <= 5; step += 1) {
    await mouse('mouseMoved', { x: point.x + (delta.x * step) / 5, y: point.y + (delta.y * step) / 5 }, { button, buttons, modifiers })
  }
  await mouse('mouseReleased', { x: point.x + delta.x, y: point.y + delta.y }, { button, modifiers })
  await sleep(SETTLE_MS)
}

// Centro de um elemento dentro do frame, em coordenadas da janela (a ponte mede; o retângulo do iframe dá o zoom).
const elementPoint = (frameId, selector) =>
  evaluate(`(async () => {
    const iframe = ${FRAME_IFRAME(frameId)}
    const channel = await import('/src/features/prototype/frameChannel.ts')
    const found = await channel.requestFrame(iframe, 'locate', { selector: ${JSON.stringify(selector)} })
    const r = iframe.getBoundingClientRect()
    const scale = r.width / iframe.clientWidth
    return found ? { x: r.left + (found.rect.left + found.rect.width / 2) * scale, y: r.top + (found.rect.top + found.rect.height / 2) * scale } : null
  })()`)

const centerOf = (js) => evaluate(`(() => { const r = (${js}).getBoundingClientRect(); return { x: r.left + Math.min(40, r.width / 2), y: r.top + r.height / 2 } })()`)

const selectedCount = () => evaluate(`${EDITOR}.selectedElements.length`)
const menuOpen = () => exists(TESTID('prototype-context-menu'))
const marksIn = (frameId, selector) =>
  evaluate(`import('/src/features/prototype/frameChannel.ts').then(async (m) => Boolean(await m.requestFrame(${FRAME_IFRAME(frameId)}, 'locate', { selector: ${JSON.stringify(selector)} })))`)
const hoverMarked = (frameId) => marksIn(frameId, '.__vokia_hover__')
const pressEscape = () => send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })

async function checkSelection(loginId) {
  check('a ferramenta padrão é Interagir', (await evaluate(`${EDITOR}.tool`)) === 'interact')
  const title = await elementPoint(loginId, '#titulo')
  await clickAt(title)
  check('o botão esquerdo não seleciona nem abre o menu', (await selectedCount()) === 0 && !(await menuOpen()))
  check('em Interagir o hover não marca o elemento', !(await hoverMarked(loginId)))
  await clickAt(title, { button: 'right' })
  check('o botão direito seleciona o elemento sob o cursor e abre o menu', (await selectedCount()) === 1 && (await menuOpen()))
  await screenshot('prototipo-botao-direito')
  await pressEscape()
  const button = await elementPoint(loginId, '#entrar')
  await clickAt(button, { button: 'right', modifiers: SHIFT })
  check('Shift + direito soma à seleção sem abrir o menu', (await selectedCount()) === 2 && !(await menuOpen()), await selectedCount())
  await clickAt(button, { button: 'right' })
  check('o direito sobre a seleção abre o menu dela inteira', (await selectedCount()) === 2 && (await menuOpen()))
  await press('prototype-menu-edit')
  const placeholder = await waitUntil(() => evaluate(`${TESTID('prototype-inline-input')}?.placeholder ?? ''`), LOAD_TIMEOUT_MS)
  check('Alterar age sobre todos os selecionados', String(placeholder).includes('2 elementos'), placeholder)
  await screenshot('prototipo-selecao-multipla')
  await clickAt(title)
  check('interagir com o protótipo não descarta o pedido em edição', await exists(TESTID('prototype-inline-input')))
  await evaluate(`${TESTID('prototype-inline-input')}.focus()`)
  await pressEscape()
  await sleep(SETTLE_MS)
  await clickAt(title, { button: 'right' })
  await pressEscape()
  await clickAt(title)
  check('interagir com o protótipo desfaz a seleção', (await selectedCount()) === 0)

  await clickAt(await centerOf(TESTID('prototype-tool-select')))
  await clickAt(title)
  check('em Selecionar o hover marca e o esquerdo seleciona sem abrir o menu', (await hoverMarked(loginId)) && (await selectedCount()) === 1 && !(await menuOpen()))
  await clickAt(button, { modifiers: SHIFT })
  check('em Selecionar, Shift + esquerdo soma à seleção', (await selectedCount()) === 2)
  await screenshot('prototipo-ferramenta-selecionar')
  await clickAt(await centerOf(TESTID('prototype-tool-interact')))
  await sleep(SETTLE_MS)
  check('voltar a Interagir tira a marcação de hover', !(await hoverMarked(loginId)))
  await clickAt(title)
}

const livePage = (heading) => `<!DOCTYPE html><html><head><meta charset="UTF-8"><style>body{padding:8px;font-size:18px}button,a,input{display:block;margin:6px;height:30px}</style></head><body>
<h1 id="titulo">${heading}</h1><button id="somar">Somar</button><p id="total"></p><ul id="lista"></ul>
<form id="form"><input id="campo" name="campo"><button id="enviar">Enviar</button></form><a id="link" href="/outra-pagina">Outra página</a>
<script>
  let total = Number(localStorage.getItem('total') || 0)
  const show = () => { document.getElementById('total').textContent = 'total ' + total }
  document.getElementById('lista').innerHTML = '<li>item desenhado pelo script</li>'
  document.getElementById('somar').addEventListener('click', () => { total += 1; localStorage.setItem('total', total); show() })
  document.getElementById('somar').addEventListener('contextmenu', () => { total = 99; show() })
  document.getElementById('campo').addEventListener('input', (e) => { document.getElementById('titulo').textContent = 'digitou ' + e.target.value })
  show()
</script></body></html>`

// O iframe tem origem opaca: a ponte devolve a árvore viva, com o que os scripts do protótipo desenharam.
const liveTree = (frameId) =>
  evaluate(`import('/src/features/prototype/frameChannel.ts').then(async (m) => JSON.stringify(await m.requestFrame(${FRAME_IFRAME(frameId)}, 'outline')))`)
const treeShows = (frameId, text) => waitUntil(async () => String(await liveTree(frameId)).includes(text), LOAD_TIMEOUT_MS)

async function checkInteraction(loginId) {
  const id = 'frame-home'
  const camera = await evaluate(`${STAGE}.style.transform`)
  await clickAt(await elementPoint(loginId, '#entrar'))
  check('o esquerdo num data-go-to navega até a outra tela', (await evaluate(`${STAGE}.style.transform`)) !== camera)
  await evaluate(`${EDITOR}.actions.fitView()`)

  await putFrame(id, 'Home', livePage('Viva'))
  check('o script roda com localStorage e desenha a tela', await treeShows(id, 'item desenhado pelo script'), await liveTree(id))
  await sleep(SETTLE_MS)
  await clickAt(await elementPoint(id, '#somar'))
  check('o esquerdo aciona o botão do protótipo', await treeShows(id, 'total 1'))
  await clickAt(await elementPoint(id, '#somar'), { button: 'right' })
  check('o direito não chega aos scripts do protótipo', !String(await liveTree(id)).includes('total 99') && (await menuOpen()))
  await pressEscape()
  await clickAt(await elementPoint(id, '#campo'))
  await send('Input.insertText', { text: 'oi' })
  check('o esquerdo foca o campo e ele aceita texto', await treeShows(id, 'digitou oi'))
  await clickAt(await elementPoint(id, '#enviar'))
  await clickAt(await elementPoint(id, '#link'))
  check('enviar formulário e abrir link não tiram o protótipo da tela', await treeShows(id, 'digitou oi'), await liveTree(id))
  await screenshot('prototipo-interativo')

  await putFrame(id, 'Home', livePage('Revisada'))
  const redrawn = (await treeShows(id, 'Revisada')) && (await treeShows(id, 'item desenhado pelo script'))
  await sleep(SETTLE_MS)
  await clickAt(await elementPoint(id, '#somar'))
  check('depois de uma revisão o protótipo continua interativo', redrawn && (await treeShows(id, 'total 1')), await liveTree(id))
  await evaluate(`${EDITOR}.actions.fitView()`)
  await sleep(SETTLE_MS)
}

const stageOffset = () => evaluate(`(() => { const m = new DOMMatrix(getComputedStyle(${STAGE}).transform); return { x: m.e, y: m.f } })()`)

async function checkPan(name, point, button, modifiers = 0) {
  const delta = { x: -90, y: -40 }
  const before = await stageOffset()
  await dragFrom(point, delta, button, modifiers)
  const after = await stageOffset()
  const moved = { x: Math.round(after.x - before.x), y: Math.round(after.y - before.y) }
  // O frame anda junto com o ponteiro, então a ponte pode perder um passo do arrasto sintético: basta seguir a direção e o porte.
  const follows = moved.x <= delta.x * 0.75 && moved.x >= delta.x - 2 && moved.y <= delta.y * 0.75 && moved.y >= delta.y - 2
  check(`${name} arrasta a tela sem abrir menu nem selecionar`, follows && !(await menuOpen()) && (await selectedCount()) === 0, { moved, menu: await menuOpen(), selected: await selectedCount() })
  await evaluate(`${EDITOR}.actions.fitView()`)
  await sleep(SETTLE_MS)
}

const backgroundPoint = () => evaluate(`(() => {
  const view = ${TESTID('prototype-canvas-view')}
  const r = view.getBoundingClientRect()
  for (let y = r.bottom - 260; y > r.top + 100; y -= 20) for (let x = r.left + 120; x < r.right - 200; x += 20) {
    const hit = document.elementFromPoint(x, y)
    if (hit && view.contains(hit) && !hit.closest('[data-frame-id], button, input')) return { x, y }
  }
  return null
})()`)
const frameTitle = (frameId) => evaluate(`(() => { const r = document.querySelector('[data-frame-id=${frameId}] [data-testid=prototype-frame-handle]').getBoundingClientRect(); return { x: r.left + 4, y: r.top + r.height / 2 } })()`)

async function checkCanvasGestures(loginId) {
  const frame = await centerOf(FRAME_IFRAME('frame-home'))
  const background = await backgroundPoint()
  const title = await frameTitle(loginId)
  await checkPan('segurar o meio sobre um frame', frame, 'middle')
  await checkPan('Ctrl + segurar o meio sobre um frame', frame, 'middle', CTRL)
  await checkPan('segurar o direito sobre um frame', frame, 'right')
  await checkPan('segurar o direito no fundo', background, 'right')
  await checkPan('Ctrl + segurar o meio no fundo', background, 'middle', CTRL)
  await checkPan('segurar o direito no título de um frame', title, 'right')
  await checkPan('segurar o meio no título de um frame', title, 'middle')
  await clickAt(await elementPoint(loginId, '#titulo'), { button: 'right' })
  check('depois de arrastar, o direito parado ainda abre o menu', (await menuOpen()) && (await selectedCount()) === 1)
  await pressEscape()
  await clickAt(background, { button: 'right' })
  check('o direito parado no fundo abre o menu do canvas', await menuOpen())
  await pressEscape()
  await clickAt(background)
  const zoom = await evaluate(`${EDITOR}.zoom`)
  await send('Input.dispatchMouseEvent', { type: 'mouseWheel', x: frame.x, y: frame.y, deltaX: 0, deltaY: -120, modifiers: CTRL })
  await sleep(SETTLE_MS)
  const zoomed = await evaluate(`${EDITOR}.zoom`)
  check('Ctrl + roda sobre um frame dá zoom no canvas', zoomed > zoom, { zoom, zoomed })
  await evaluate(`${EDITOR}.actions.fitView()`)
  await sleep(SETTLE_MS)
}

async function checkHelp() {
  check('a ajuda do canvas vem aberta na primeira vez', await exists(TESTID('prototype-help')))
  const box = await evaluate(`(() => { const r = ${TESTID('prototype-help')}.getBoundingClientRect(); const v = ${TESTID('prototype-canvas-view')}.getBoundingClientRect(); const hit = document.elementFromPoint(r.left + 20, r.bottom - 20); return { right: v.right - r.right, bottom: v.bottom - r.bottom, visible: ${TESTID('prototype-help')}.contains(hit) } })()`)
  const icons = await evaluate(`[...document.querySelectorAll('[data-testid=project-pages-island] button[data-testid]')].map((b) => b.dataset.testid)`)
  check('no modo compacto das páginas, Files vem logo antes de Diff', icons.indexOf('project-pages-files') === icons.indexOf('project-page-diff') - 1, icons)
  check('ela fica no canto inferior direito, por cima do canvas', box.right >= 0 && box.right < 120 && box.bottom >= 0 && box.bottom < 120 && box.visible, box)
  const compact = await evaluate(`(() => { const el = ${TESTID('prototype-help')}; const r = el.getBoundingClientRect(); return { width: r.width, height: r.height, icons: el.querySelectorAll('li svg').length, rows: el.querySelectorAll('li').length } })()`)
  check('a ajuda é compacta, com teclas desenhadas em cada ação', compact.width < 260 && compact.height < 260 && compact.icons >= compact.rows, compact)
  await screenshot('prototipo-ajuda-aberta')
  await viewport(1000, 900)
  await sleep(SETTLE_MS)
  check('em tela menor a ajuda começa minimizada', !(await exists(TESTID('prototype-help'))) && (await exists(TESTID('prototype-help-open'))))
  await screenshot('prototipo-ajuda-tela-menor')
  await viewport(1600, 1000)
  await waitUntil(() => exists(TESTID('prototype-help')), LOAD_TIMEOUT_MS)
  await clickAt(await centerOf(TESTID('prototype-help-close')))
  check('fechar deixa só o ícone de ajuda', !(await exists(TESTID('prototype-help'))) && (await exists(TESTID('prototype-help-open'))))
  await clickAt(await centerOf(TESTID('prototype-help-open')))
  check('o ícone reabre a ajuda', await exists(TESTID('prototype-help')))
  await press('artifacts-back')
  await waitUntil(async () => (await evaluate(`${ENTRIES}.length`)) > 0, LOAD_TIMEOUT_MS)
  await clickElement(`${ENTRIES}.find((b) => b.getAttribute('aria-label').includes(${JSON.stringify(TITLE)}))`)
  const minimized = await waitUntil(() => exists(TESTID('prototype-help-open')), LOAD_TIMEOUT_MS)
  check('depois de fechada uma vez, ela volta minimizada', minimized && !(await exists(TESTID('prototype-help'))))
  const saved = await mustInvoke('get_settings', {})
  check('a preferência fica gravada', JSON.stringify(saved).includes('prototype_help_dismissed'), Object.keys(saved))
  await waitUntil(async () => (await evaluate(COUNT('prototype-html-frame'))) === 3, LOAD_TIMEOUT_MS)
  await sleep(SETTLE_MS)
}

const areaState = () => evaluate(`(() => { const a = ${EDITOR}.selectedArea; return { shown: Boolean(${TESTID('prototype-area')}), selected: ${EDITOR}.selectedElements.length, paths: (a?.frames ?? []).flatMap((f) => f.covered.map((e) => e.path)), finds: (a?.frames ?? []).flatMap((f) => f.covered.map((e) => e.source?.find ?? null)), frames: a ? a.frames.map((f) => ({ id: f.frameId, container: f.container?.path, near: f.near.map((n) => n.path) })) : null } })()`)

// Termina com o botão do Login marcado por área: o pedido da ActionBar, em seguida, tem que levar esse alvo.
async function checkArea(loginId) {
  await clickAt(await centerOf(TESTID('prototype-tool-select')))
  const title = await elementPoint(loginId, '#titulo')
  const button = await elementPoint(loginId, '#entrar')
  const iframe = await evaluate(`(() => { const r = ${FRAME_IFRAME(loginId)}.getBoundingClientRect(); return { left: r.left, top: r.top, right: r.right, bottom: r.bottom } })()`)

  await dragFrom({ x: iframe.left + 3, y: iframe.top + 3 }, { x: iframe.right - iframe.left - 8, y: button.y - iframe.top + 30 })
  // Um bloco inteiro dentro da área é descrito uma vez só, com o código de tudo que está nele.
  const covering = async () => { const now = await areaState(); return now.paths.length ? now : false }
  const both = await waitUntil(covering, LOAD_TIMEOUT_MS)
  check('arrastar dentro do frame marca a área e descreve o que há nela', both && both.shown && ['id="titulo"', 'id="entrar"'].every((code) => both.finds.some((find) => find?.includes(code))), both || (await areaState()))
  const marked = await marksIn(loginId, '.__vokia_selected__, .__vokia_hover__')
  check('a área não seleciona nem contorna os elementos dentro dela', both && both.selected === 0 && !marked, { selected: both && both.selected, marked })
  check('soltar a área abre o menu de ações', await menuOpen())
  check('dá para comentar na área', await exists(TESTID('prototype-menu-comment')))
  await screenshot('prototipo-area-marcada')
  await pressEscape()

  const empty = { x: iframe.right - 60, y: iframe.bottom - 50 }
  await dragFrom(empty, { x: 45, y: 35 })
  const blank = await waitUntil(async () => { const now = await areaState(); return now.frames?.[0]?.near.length ? now : false }, LOAD_TIMEOUT_MS)
  check('área sem elemento guarda o frame, o bloco em volta e os vizinhos', blank && blank.shown && blank.paths.length === 0 && blank.frames[0].id === loginId && Boolean(blank.frames[0].container), blank || (await areaState()))
  await pressEscape()

  const titleBar = await frameTitle(loginId)
  const from = { x: iframe.left - 14, y: titleBar.y - 24 }
  await dragFrom(from, { x: title.x + 30 - from.x, y: title.y + 12 - from.y })
  const crossed = await waitUntil(async () => { const now = await areaState(); return now.frames?.length ? now : false }, LOAD_TIMEOUT_MS)
  check('a área pode começar no fundo e entrar no frame', crossed && crossed.shown && crossed.frames[0].id === loginId, crossed || (await areaState()))
  await pressEscape()
  await clickAt(await backgroundPoint())
  check('clicar no fundo desfaz a área', !(await areaState()).shown)

  await dragFrom({ x: iframe.left + 3, y: button.y - 6 }, { x: iframe.right - iframe.left - 8, y: 14 })
  const target = await waitUntil(covering, LOAD_TIMEOUT_MS)
  check('a área entrega o trecho exato do código do elemento', target && target.paths.includes('#entrar') && target.finds.some((find) => find?.includes('id="entrar"')), target || (await areaState()))
  await pressEscape()
}

async function checkFrameDrag() {
  // Enquadra tudo (o zoom fica abaixo de 100%) para a alça estar visível e o arraste exercitar a divisão pelo zoom.
  await evaluate(`${EDITOR}.actions.fitView()`)
  await sleep(SETTLE_MS)
  // Marca o canvas montado: se a gravação remontasse a vista, a marca e a câmera se perderiam (a tela piscaria).
  await evaluate(`${TESTID('prototype-canvas-view')}.__e2eMark = true`)
  const camera = await evaluate(`({ zoom: ${EDITOR}.zoom, transform: ${STAGE}.style.transform })`)
  // O título, no começo da alça: com zoom baixo o centro cai no seletor de dispositivo, que não arrasta.
  const handle = await evaluate(`(() => { const r = document.querySelector('[data-frame-id=frame-home] [data-testid=prototype-frame-handle]').getBoundingClientRect(); return { x: r.left + 4, y: r.top + r.height / 2 } })()`)
  const start = JSON.parse((await mustInvoke('get_artifact', { projectId, id: docId })).body).frames.find((f) => f.id === 'frame-home')
  await dragFrom(handle, { x: 160, y: 140 })
  const moved = await waitUntil(async () => {
    const frame = JSON.parse((await mustInvoke('get_artifact', { projectId, id: docId })).body).frames.find((f) => f.id === 'frame-home')
    return frame.x > start.x && frame.y > start.y ? frame : false
  }, LOAD_TIMEOUT_MS)
  check('arrastar a linha de título move só aquele frame e grava a posição', Boolean(moved), { start: [start.x, start.y], moved: moved && [moved.x, moved.y] })
  await sleep(SETTLE_MS)
  const kept = await evaluate(`({ mark: ${TESTID('prototype-canvas-view')}.__e2eMark === true, zoom: ${EDITOR}.zoom, transform: ${STAGE}.style.transform })`)
  check('mover um frame mantém o canvas montado, o zoom e a posição da tela', kept.mark && kept.zoom === camera.zoom && kept.transform === camera.transform, { camera, kept })
  const expected = Math.round(160 / camera.zoom)
  check('com zoom, o frame acompanha o cursor (deslocamento dividido pelo zoom)', moved && Math.abs(moved.x - start.x - expected) <= 3, { expected, got: moved && moved.x - start.x })
  await evaluate(`${EDITOR}.actions.fitView()`)
  await screenshot('prototipo-frame-arrastado')
}

async function checkFrameResize(frameId) {
  const saved = async () => JSON.parse((await mustInvoke('get_artifact', { projectId, id: docId })).body).frames.find((f) => f.id === frameId)
  const box = () => evaluate(`(() => { const r = document.querySelector('[data-frame-id=${frameId}] [data-proto-frame]').getBoundingClientRect(); return { width: r.width, height: r.height } })()`)
  const handle = (edge) => evaluate(`(() => { const r = document.querySelector('[data-frame-id=${frameId}] [data-testid=prototype-resize-${edge}]').getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 } })()`)
  const drag = async (edge, delta) => {
    const start = await saved()
    const point = await handle(edge)
    const hit = await evaluate(`document.elementFromPoint(${point.x}, ${point.y})?.dataset.testid ?? null`)
    check(`a alça ${edge} recebe o ponteiro`, hit === `prototype-resize-${edge}`, hit)
    await dragFrom(point, delta)
    const changed = await waitUntil(async () => {
      const now = await saved()
      return now.width !== start.width || now.height !== start.height ? now : false
    }, LOAD_TIMEOUT_MS)
    await sleep(SETTLE_MS)
    return { start, now: changed || start, zoom: await evaluate(`${EDITOR}.zoom`), box: await box() }
  }
  const size = ({ start, now, box: shown }) => ({ start: [start.width, start.height], now: [now.width, now.height], shown })
  await evaluate(`${EDITOR}.actions.fitView()`)
  await sleep(SETTLE_MS)

  const gaps = await evaluate(`(() => {
    const frame = document.querySelector('[data-frame-id=${frameId}] [data-proto-frame]').getBoundingClientRect()
    const at = (edge) => document.querySelector('[data-frame-id=${frameId}] [data-testid=prototype-resize-' + edge + ']').getBoundingClientRect()
    return { right: at('right').right - frame.right, bottom: at('bottom').bottom - frame.bottom, corner: at('corner').right - frame.right }
  })()`)
  check('as alças ficam coladas na borda do frame', Object.values(gaps).every((gap) => gap > 0 && gap <= 6.5), gaps)
  const cornerPoint = await handle('corner')
  await mouse('mouseMoved', cornerPoint, { button: 'none', clickCount: 0 })
  await sleep(SETTLE_MS)
  await screenshot('prototipo-alca-canto')

  const corner = await drag('corner', { x: 60, y: 50 })
  const near = (got, px) => Math.abs(got - px / corner.zoom) <= 3
  check('arrastar o canto muda largura e altura, acompanha o cursor e grava', near(corner.now.width - corner.start.width, 60) && near(corner.now.height - corner.start.height, 50), size(corner))
  check('a tela mostra o tamanho gravado', Math.abs(corner.box.width - corner.now.width * corner.zoom) <= 2 && Math.abs(corner.box.height - corner.now.height * corner.zoom) <= 2, size(corner))
  check('o seletor de dispositivo mostra a medida real', (await evaluate(`document.querySelector('[data-frame-id=${frameId}] select').selectedOptions[0].textContent`)).includes(`${corner.now.width}×${corner.now.height}`))
  await screenshot('prototipo-frame-redimensionado')

  const bottom = await drag('bottom', { x: 40, y: 40 })
  check('a borda de baixo muda só a altura', bottom.now.width === bottom.start.width && bottom.now.height > bottom.start.height, size(bottom))
  const right = await drag('right', { x: -40, y: 40 })
  check('a borda direita muda só a largura', right.now.height === right.start.height && right.now.width < right.start.width, size(right))
  const tiny = await drag('corner', { x: -300, y: -200 })
  check('o frame não encolhe além do mínimo', tiny.now.width === 240 && tiny.now.height === 160, size(tiny))
  const { x, y } = corner.start
  check('redimensionar não move o frame', tiny.now.x === x && tiny.now.y === y, { x, y, now: [tiny.now.x, tiny.now.y] })
  const { title, width, height, device } = corner.start
  await mustInvoke('prototype_put_frame', { projectId, id: docId, frameId, title, width, height, device })
  await sleep(SETTLE_MS)
  await evaluate(`${EDITOR}.actions.fitView()`)
  await sleep(SETTLE_MS)
}

async function checkSubActionsBar() {
  const layout = await evaluate(`(() => {
    const sub = ${SUB_BAR}.getBoundingClientRect()
    const pill = ${BAR_FORM}.getBoundingClientRect()
    return { above: sub.bottom <= pill.top, radius: getComputedStyle(${SUB_BAR}).borderRadius, inPill: Boolean(document.querySelector('form [data-testid=prototype-sub-actions]')) }
  })()`)
  check('as ações do protótipo ficam na SubActionsBar, acima da ActionBar', layout.above && !layout.inPill, layout)
  check('a SubActionsBar é arredondada como a ActionBar', parseFloat(layout.radius) >= 24, layout.radius)
  await viewport(720, 900)
  await sleep(SETTLE_MS)
  const narrow = await evaluate(`(() => { const r = ${SUB_BAR}.getBoundingClientRect(); return { left: r.left, right: r.right, width: innerWidth } })()`)
  check('em janela estreita a SubActionsBar cabe na tela', narrow.left >= 0 && narrow.right <= narrow.width, narrow)
  await screenshot('prototipo-subactions-estreita')
  await viewport(1600, 1000)
  await sleep(SETTLE_MS)
}

async function checkBarRequest() {
  // Com o protótipo aberto a pílula fica recolhida: o campo aparece ao passar o mouse.
  await mouse('mouseMoved', await centerOf(BAR_FORM), { button: 'none', clickCount: 0 })
  await evaluate(`${BAR_FORM}.dispatchEvent(new PointerEvent('pointerenter'))`)
  const opened = await waitUntil(() => exists(BAR_INPUT), LOAD_TIMEOUT_MS)
  if (!opened) {
    const state = await evaluate(`({ form: ${BAR_FORM}?.outerHTML.slice(0, 1500), hover: document.elementFromPoint(innerWidth / 2, innerHeight - 40)?.outerHTML.slice(0, 300) })`)
    check('passar o mouse na ActionBar abre o campo', false, state)
    return
  }
  const placeholder = await evaluate(`${BAR_INPUT}.placeholder`)
  check('o campo da ActionBar anuncia o agente do protótipo', placeholder.includes('Argo'), placeholder)
  await evaluate(`${BAR_INPUT}.focus()`)
  await send('Input.insertText', { text: 'Deixe o botão maior' })
  const args = await captureIpc('send_request', () => send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, text: '\r' }), { block: true })
  check('o pedido da ActionBar vai ao agente do protótipo', args?.to === AGENT, args?.to)
  const text = String(args?.text ?? '')
  check('o pedido leva o link do protótipo', text.includes(`artifact://${docId}`), text)
  check('o pedido leva a área, o caminho e o trecho pronto para o patch', ['Área marcada', 'só para o que está nessa área', '#entrar', 'Trecho exato', 'id="entrar"'].every((part) => text.includes(part)) && !text.includes('__vokia_'), text)
  await clickAt(await centerOf(TESTID('prototype-tool-interact')))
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
}

async function checkFitAndNewFrame() {
  const fit = await evaluate(`(() => {
    const view = ${TESTID('prototype-canvas-view')}.getBoundingClientRect()
    const frames = [...document.querySelectorAll('[data-frame-id]')].map((f) => f.getBoundingClientRect())
    return { inside: frames.every((f) => f.left >= view.left - 1 && f.right <= view.right + 1 && f.top >= view.top - 1), count: frames.length }
  })()`)
  check('o protótipo abre com o zoom ajustado mostrando todas as telas', fit.inside && fit.count >= 3, fit)
  await press('prototype-add-frame')
  await waitUntil(() => exists(TESTID('prototype-add-frame-desktop')), LOAD_TIMEOUT_MS)
  await press('prototype-add-frame-desktop')
  const prefilled = await waitUntil(async () => {
    const value = await evaluate(`${BAR_INPUT}?.value ?? ''`)
    return value.includes('Desktop') && value.includes('1280') ? value : false
  }, LOAD_TIMEOUT_MS)
  const focused = await evaluate(`document.activeElement === ${BAR_INPUT}`)
  check('Novo frame só preenche o pedido na ActionBar, com o foco no campo', Boolean(prefilled) && focused, { prefilled, focused })
  await evaluate(`(() => { const el = ${BAR_INPUT}; const set = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(el), 'value').set; set.call(el, ''); el.dispatchEvent(new Event('input', { bubbles: true })) })()`)
  await sleep(SETTLE_MS)
}

// O conteúdo do zip chega ao Rust de verdade, como ao soltar o arquivo na página.
async function checkDrop(zip) {
  const base64 = readFileSync(zip).toString('base64')
  const kindOf = (name, bytes) => evaluate(`(async () => {
    const { importArtifactFile } = await import('/src/features/artifacts/artifactApi.ts')
    const bytes = Uint8Array.from(atob(${JSON.stringify(bytes)}), (c) => c.charCodeAt(0))
    return (await importArtifactFile(${projectId}, new File([bytes], ${JSON.stringify(name)}))).kind
  })()`)
  check('soltar o zip do protótipo cria um protótipo', (await kindOf('loja.zip', base64)) === 'prototipo')
  check('soltar outro zip continua criando um arquivo', (await kindOf('outro.zip', Buffer.from('não é protótipo').toString('base64'))) === 'arquivo')
}

async function checkCardExport() {
  const target = mkdtempSync(join(tmpdir(), 'vokia-e2e-card-'))
  try {
    const zip = join(target, 'card.zip')
    await evaluate(`(() => {
      const card = [...document.querySelectorAll('[data-testid^=artifacts-group-] button[aria-label]:not([aria-expanded])')].find((el) => el.textContent.includes(${JSON.stringify(TITLE)}))
      const box = card.getBoundingClientRect()
      card.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: box.x + 20, clientY: box.y + 20 }))
    })()`)
    await waitUntil(() => exists(TESTID('artifact-menu-export')), LOAD_TIMEOUT_MS)
    const asked = await captureIpc('pick_prototype_zip_target', () => press('artifact-menu-export'), { respond: zip })
    check('Exportar no card do protótipo pede um .zip, não um .md', asked?.suggestedName === `${TITLE}.zip`, asked)
    const written = await waitUntil(() => existsSync(zip) && readFileSync(zip).subarray(0, 2).toString() === 'PK', LOAD_TIMEOUT_MS)
    check('Exportar no card grava o zip', written)
  } finally {
    rmSync(target, { recursive: true, force: true })
  }
}

async function checkImport(zip) {
  const original = JSON.parse((await mustInvoke('get_artifact', { projectId, id: docId })).body)
  await press('artifacts-back')
  await waitUntil(() => exists(TESTID('plan-import-open-dialog')), LOAD_TIMEOUT_MS)
  check('a página de artefatos tem um só botão de importar', !(await exists(TESTID('prototype-import'))))
  await checkCardExport()
  await press('plan-import-open-dialog')
  await waitUntil(() => exists(TESTID('plan-import-pick')), LOAD_TIMEOUT_MS)
  const picked = { name: 'loja.zip', text: '', prototype: { path: zip, title: TITLE } }
  await captureIpc('pick_import_file', () => press('plan-import-pick'), { respond: picked })
  const found = await waitUntil(() => evaluate(`${TESTID('artifact-import-prototype')}?.textContent.trim()`), LOAD_TIMEOUT_MS)
  check('o importador reconhece o protótipo e dispensa título e triagem', found?.includes(TITLE) && !(await exists(TESTID('plan-import-title'))) && !(await exists(TESTID('plan-import-continue'))), found)
  await screenshot('prototipo-importar')
  await press('artifact-import-submit')
  const opened = await waitUntil(() => evaluate(`${EDITOR}.mainDocumentId`), LOAD_TIMEOUT_MS)
  check('importar o zip abre um protótipo novo no canvas', Boolean(opened) && opened !== docId, { opened, docId })
  const copy = JSON.parse((await mustInvoke('get_artifact', { projectId, id: opened })).body)
  const screens = (body) => JSON.stringify(body.frames.map(({ id, title, html, x, y, width, height }) => ({ id, title, html, x, y, width, height })))
  check('o importado tem as mesmas telas, posições e código', screens(copy) === screens(original), { frames: copy.frames.length })
  const drawn = await waitUntil(async () => (await evaluate(COUNT('prototype-html-frame'))) === original.frames.length, LOAD_TIMEOUT_MS)
  check('todas as telas importadas aparecem', drawn)
  await screenshot('prototipo-importado')
}

async function checkExport() {
  const target = mkdtempSync(join(tmpdir(), 'vokia-e2e-export-'))
  try {
    const zip = join(target, 'loja.zip')
    const asked = await captureIpc('pick_prototype_zip_target', () => press('prototype-export'), { respond: zip })
    check('exportar pede onde salvar o zip, já com o nome do protótipo', asked?.suggestedName === `${TITLE}.zip`, asked)
    const written = await waitUntil(() => existsSync(zip), LOAD_TIMEOUT_MS)
    check('a exportação grava o zip escolhido', written, zip)
    const balloon = await waitUntil(() => evaluate(`(() => {
      const note = [...document.querySelectorAll('p')].find((p) => p.textContent.includes(${JSON.stringify(target.split(/[\\/]/).pop())}))
      if (!note) return false
      const box = note.getBoundingClientRect()
      return box.bottom <= ${SUB_BAR}.getBoundingClientRect().top
    })()`), LOAD_TIMEOUT_MS)
    check('o aviso de exportado aparece acima das duas barras', balloon)
    await screenshot('prototipo-exportado')
    const before = await evaluate(`document.querySelectorAll('[data-testid=balloon-close]').length`)
    await clickAt(await evaluate(`(() => { const r = [...document.querySelectorAll('[data-testid=balloon-close]')].at(-1).getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 } })()`))
    await sleep(SETTLE_MS)
    check('o X do aviso amarelo fecha só ele', before > 0 && (await evaluate(`document.querySelectorAll('[data-testid=balloon-close]').length`)) === before - 1, before)
    await checkImport(zip)
    await checkDrop(zip)
  } finally {
    rmSync(target, { recursive: true, force: true })
  }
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
  await checkHelp()
  await checkFitAndNewFrame()
  await checkLiveRevision(loginId)
  await checkComment(loginId)
  await checkSelection(loginId)
  await checkCanvasGestures(loginId)
  await checkInspector(loginId)
  await checkSubActionsBar()
  await checkArea(loginId)
  await checkBarRequest()
  await checkHistory(loginId)
  await checkFrameDrag()
  await checkFrameResize(loginId)
  await checkInteraction(loginId)
  await checkExport()
  const errors = await evaluate('window.__errs')
  check('sem exceções não tratadas no WebView', errors.length === 0, errors)
} finally {
  cdp.close()
  rmSync(folder, { recursive: true, force: true })
}
process.exit(run.report())
