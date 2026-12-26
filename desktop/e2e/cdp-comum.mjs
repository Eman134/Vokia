// Cliente CDP mínimo compartilhado pelos E2E que falam com o app Tauri aberto (persistencia, configuracoes).
import { mkdirSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { APP_MOUNTED_JS } from './store-acessor.mjs'

const POLL_MS = 250
const DEFAULT_MOUNT_TIMEOUT_MS = 90000
// O front envia o projeto da store `projects` em cada pedido: selecionar por invoke exige recarregar a store.
export const RELOAD_PROJECTS_JS = `document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('projects').load()`

// Banco novo abre no onboarding, sem barra de pedido: o projeto de base só serve depois de ir para as conversas.
const OPEN_CONVERSATIONS_JS = `document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('navigation').openConversation()`
const COMPOSER_PRESENT_JS = `Boolean(document.querySelector('form input[role=\"combobox\"]'))`
// O campo só existe com a barra expandida (ComposerField: v-if !composerHidden); o pointerenter do form expande a barra como o mouse faria.
const HOVER_BAR_JS = `document.querySelector('form')?.dispatchEvent(new PointerEvent('pointerenter'))`
const COMPOSER_TIMEOUT_MS = 15000
const PROJECT_IN_STORE_TIMEOUT_MS = 15000

export const BASE_PROJECT_NAME = 'Projeto de base E2E'
const PROJECT_IN_STORE_JS = `document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('projects').projects.some((project) => project.name === '${BASE_PROJECT_NAME}' && project.selected)`
export const BASE_PROJECT_FOLDER = join(tmpdir(), 'vokia-e2e-projeto-base')
const BASE_PROJECT_ICON = 'folder'

export const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms))

// Repete `read` até devolver algo diferente de null/undefined/false; devolve esse valor, ou null se o prazo acabar.
export async function waitUntil(read, timeoutMs = 5000) {
  const deadline = Date.now() + timeoutMs
  for (;;) {
    const value = await read()
    if (value !== null && value !== undefined && value !== false) return value
    if (Date.now() > deadline) return null
    await sleep(POLL_MS)
  }
}

// O aviso de atualização dos CLIs da máquina e o tour guiado do primeiro uso abrem no canto inferior direito
// e cobrem botões da página. Fecha os dois como o usuário faria (X do aviso, "pular" do tour).
export async function dismissCornerOverlays(evaluate) {
  const stores = `document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s`
  await evaluate(`${stores}.get('providers').dismissUpdatePopup()`)
  await evaluate(`${stores}.get('guidedTour')?.skipAll()`)
}

// Escrever só o `locale` não basta: en-US é carregado sob demanda por quem o app usa para trocar de idioma.
export const applyLanguage = (evaluate, language) =>
  evaluate(`import('/src/i18n/index.ts').then((i18n) => i18n.applyAppLanguage(${JSON.stringify(language)}))`)

// Devolve { ok } ou { err }: err é a string rejeitada pelo comando ou, para ProjectError, o objeto { code, message }.
export const createInvoke = (evaluate) => (cmd, args = {}) =>
  evaluate(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)}).then((ok) => ({ ok }), (err) => ({ err: typeof err === 'object' && err !== null && !(err instanceof Error) ? err : String(err) }))`)

// Pedido ao agente exige projeto selecionado com pasta; o projeto padrão não tem. Qualquer pasta existente serve:
// ela fica fixa em tmpdir, para sobreviver às fases e execuções.
// `composer: false` para roteiros que pedem por invoke: na página de conversas a barra não traz mais o campo (dbb4a051).
export async function selectBaseProject(evaluate, { composer = true } = {}) {
  const invoke = createInvoke(evaluate)
  mkdirSync(BASE_PROJECT_FOLDER, { recursive: true })
  const listed = await invoke('list_projects')
  if (listed.err !== undefined) throw new Error(`list_projects falhou: ${JSON.stringify(listed.err)}`)
  let project = listed.ok.find((item) => item.name === BASE_PROJECT_NAME)
  if (project === undefined) {
    const input = { name: BASE_PROJECT_NAME, symbol: BASE_PROJECT_ICON, description: '', origin: { kind: 'folder', path: BASE_PROJECT_FOLDER } }
    const created = await invoke('create_project', { input })
    if (created.err !== undefined) throw new Error(`create_project falhou: ${JSON.stringify(created.err)}`)
    project = created.ok
  }
  const selected = await invoke('select_project', { id: project.id })
  if (selected.err !== undefined) throw new Error(`select_project falhou: ${JSON.stringify(selected.err)}`)
  // Um load() do início do app pode terminar depois da criação do projeto e devolver a lista vazia: recarrega até a store enxergá-lo.
  const stored = await waitUntil(async () => {
    await evaluate(RELOAD_PROJECTS_JS)
    return evaluate(PROJECT_IN_STORE_JS)
  }, PROJECT_IN_STORE_TIMEOUT_MS)
  if (stored === null) throw new Error('a store de projetos não enxergou o projeto de base')
  await evaluate(OPEN_CONVERSATIONS_JS)
  if (!composer) return project
  await evaluate(HOVER_BAR_JS)
  if (!(await waitUntil(() => evaluate(COMPOSER_PRESENT_JS), COMPOSER_TIMEOUT_MS))) {
    throw new Error('a barra de pedido não apareceu depois de selecionar o projeto de base')
  }
  return project
}

export function createCdp({ port, appUrlPrefix, mountTimeoutMs = DEFAULT_MOUNT_TIMEOUT_MS }) {
  let socket
  let nextId = 1
  const pending = new Map()
  const eventHandlers = new Map()

  async function connect() {
    const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json()
    const target = targets.find((item) => item.type === 'page' && item.url.startsWith(appUrlPrefix))
    if (!target) {
      throw new Error(`página da Vokia não encontrada no CDP ${port} (${appUrlPrefix})`)
    }
    socket = new WebSocket(target.webSocketDebuggerUrl)
    await new Promise((resolve, reject) => {
      socket.addEventListener('open', resolve, { once: true })
      socket.addEventListener('error', () => reject(new Error('falha ao conectar no CDP')), { once: true })
    })
    socket.addEventListener('message', (event) => {
      const message = JSON.parse(event.data)
      eventHandlers.get(message.method)?.(message.params)
      const waiter = pending.get(message.id)
      if (waiter === undefined) return
      pending.delete(message.id)
      if (message.error) waiter.reject(new Error(message.error.message))
      else waiter.resolve(message.result)
    })
  }

  const close = () => socket?.close()

  const on = (method, handler) => eventHandlers.set(method, handler)

  const send = (method, params = {}) =>
    new Promise((resolve, reject) => {
      const id = nextId
      nextId += 1
      pending.set(id, { resolve, reject })
      socket.send(JSON.stringify({ id, method, params }))
    })

  async function evaluate(expression) {
    const { result, exceptionDetails } = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true })
    if (exceptionDetails) {
      throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text)
    }
    return result.value
  }

  // O store `team` só existe depois que o App monta: serve de sinal de "app pronto".
  async function waitForAppMount() {
    const deadline = Date.now() + mountTimeoutMs
    while (!(await evaluate(APP_MOUNTED_JS))) {
      if (Date.now() > deadline) throw new Error(`app Vue não montou em ${mountTimeoutMs} ms`)
      await sleep(POLL_MS)
    }
  }

  async function clickElement(elementJs) {
    const point = await evaluate(`(() => {
      const element = ${elementJs}
      if (!element) return null
      element.scrollIntoView({ block: 'center' })
      const box = element.getBoundingClientRect()
      return { x: box.left + box.width / 2, y: box.top + box.height / 2 }
    })()`)
    if (point === null) throw new Error(`elemento não encontrado: ${elementJs}`)
    const mouse = { x: point.x, y: point.y, button: 'left', clickCount: 1 }
    await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseMoved' })
    await send('Input.dispatchMouseEvent', { ...mouse, type: 'mousePressed' })
    await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseReleased' })
  }

  return { connect, close, on, send, evaluate, waitForAppMount, invoke: createInvoke(evaluate), clickElement }
}
