// Apoio dos E2E de app real que digitam na barra de ação (menções inline): foco, digitação, teclas, menu do @, captura de send_request e feed.
import { sleep, waitUntil } from './cdp-comum.mjs'
import { STORE } from './store-acessor.mjs'

const SETTLE_MS = 400
const SEND_TIMEOUT_MS = 8000
const IDLE_TIMEOUT_MS = 30000
const MENU_TIMEOUT_MS = 1500
const REPLY_TIMEOUT_MS = 30000
export { STORE }
const INPUT_SELECTOR = 'form input[role="combobox"]'
const PILL_EL = `document.querySelector('form:has(input[role="combobox"])')`
export const INPUT_EL = `document.querySelector('${INPUT_SELECTOR}')`
const ALL_IDLE_JS = `Object.values(${STORE('team')}.states).every((state) => state === 'idle')`
const KEYS = {
  Enter: { key: 'Enter', code: 'Enter', vk: 13, text: '\r' },
  Escape: { key: 'Escape', code: 'Escape', vk: 27 },
  ArrowDown: { key: 'ArrowDown', code: 'ArrowDown', vk: 40 },
  ArrowUp: { key: 'ArrowUp', code: 'ArrowUp', vk: 38 },
  Backspace: { key: 'Backspace', code: 'Backspace', vk: 8 },
}
const MENU_OPTIONS_JS = `[...document.querySelectorAll('[role="listbox"] [role="option"]')]`
const FOCUS_FIELD_TIMEOUT_MS = 20000
const DISMISS_LIMIT_NOTICE_JS = `[...document.querySelectorAll('button')].filter((button) => ['Agora não', 'Esperar', 'Ok'].includes(button.textContent.trim())).forEach((button) => button.click())`

export function createComposer(cdp) {
  const { evaluate, send, clickElement } = cdp

  // A barra recolhida esconde o campo: o mouse entra pela pílula, ela cresce, e só então o campo é clicado.
  async function focus() {
    // O uso real da conta pode passar do limite e cobrir o composer com um aviso: ele é dispensado, não faz parte do que se testa.
    await evaluate(DISMISS_LIMIT_NOTICE_JS)
    await waitUntil(() => evaluate(`Boolean(${PILL_EL})`), FOCUS_FIELD_TIMEOUT_MS)
    if (!(await evaluate(`Boolean(${PILL_EL})`))) throw new Error('composer ausente: ' + (await evaluate('location.href + " | " + document.body.innerText.slice(0, 1500)')))
    const point = await evaluate(`(() => { const b = ${PILL_EL}.getBoundingClientRect(); return { x: b.left + b.width / 2, y: b.top + b.height / 2 } })()`)
    await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: point.x, y: point.y })
    await sleep(SETTLE_MS)
    // O campo pode demorar a montar depois que a pílula cresce: clicar antes disso acha null.
    await waitUntil(() => evaluate(`Boolean(${INPUT_EL})`), FOCUS_FIELD_TIMEOUT_MS)
    await clickElement(INPUT_EL)
  }
  async function clear() {
    await evaluate(`(() => { const i = ${INPUT_EL}; i.value = ''; i.dispatchEvent(new Event('input', { bubbles: true })) })()`)
    await sleep(SETTLE_MS)
  }
  async function type(text) {
    await send('Input.insertText', { text })
    await sleep(SETTLE_MS)
  }
  async function press(name) {
    const { key, code, vk, text } = KEYS[name]
    await send('Input.dispatchKeyEvent', { type: 'keyDown', key, code, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk, text })
    await send('Input.dispatchKeyEvent', { type: 'keyUp', key, code, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk })
    await sleep(SETTLE_MS)
  }
  // Troca um trecho do rascunho sem esvaziá-lo, como o usuário editando no meio do texto.
  async function replaceRange(start, end, text) {
    await evaluate(`(() => { const i = ${INPUT_EL}; i.focus(); i.setSelectionRange(${start}, ${end}) })()`)
    await type(text)
  }

  const readMenuNames = () => evaluate(`${MENU_OPTIONS_JS}.map((option) => option.querySelector('b')?.textContent.trim())`)
  // A lista aparece depois do filtro; só um menu vazio espera o prazo inteiro.
  const menuNames = async () => (await waitUntil(async () => ((await readMenuNames()).length > 0 ? readMenuNames() : null), MENU_TIMEOUT_MS)) ?? []
  const selectedName = () => evaluate(`${MENU_OPTIONS_JS}.find((option) => option.getAttribute('aria-selected') === 'true')?.querySelector('b')?.textContent.trim() ?? null`)
  const field = () => evaluate(`(() => { const i = ${INPUT_EL}; return { value: i.value, expanded: i.getAttribute('aria-expanded') } })()`)
  const highlighted = () => evaluate(`[...document.querySelectorAll('form div[aria-hidden="true"] span.text-accent')].map((span) => span.textContent)`)
  const noAgentMenu = () => evaluate(`document.querySelector('[role="listbox"]') === null && document.body.innerText.includes('Nenhum agente')`)
  const lastCaption = () => evaluate(`(() => { const bubble = [...document.querySelectorAll('div.justify-end')].at(-1); return [...(bubble?.querySelectorAll('span') ?? [])].map((span) => span.textContent.trim()).find((text) => text.startsWith('Para ')) ?? null })()`)

  async function installRequestLog() {
    await evaluate(`(() => {
      if (window.__requestLog) return
      window.__requestLog = []
      const originalFetch = window.fetch.bind(window)
      // O invoke do Tauri não é regravável: a captura é no fetch do canal IPC.
      window.fetch = (input, init) => {
        const url = typeof input === 'string' ? input : input.url
        if (url.includes('send_request')) {
          const body = typeof init?.body === 'string' ? init.body : new TextDecoder().decode(init.body)
          window.__requestLog.push(JSON.parse(body))
        }
        return originalFetch(input, init)
      }
      window.__errors = []
      window.addEventListener('error', (event) => window.__errors.push(String(event.message)))
      window.addEventListener('unhandledrejection', (event) => window.__errors.push(String(event.reason)))
    })()`)
  }
  const sentRequests = () => evaluate('JSON.parse(JSON.stringify(window.__requestLog))')
  const errors = () => evaluate('window.__errors')
  const waitReply = (to) => waitUntil(async () => ((await feedArrows()).includes(`${to}>user`) ? true : null), REPLY_TIMEOUT_MS)
  const waitIdle = () => waitUntil(async () => ((await evaluate(ALL_IDLE_JS)) ? true : null), IDLE_TIMEOUT_MS)
  const feedArrows = () => evaluate(`${STORE('team')}.feed.filter((entry) => entry.type === 'message').map((entry) => entry.from + '>' + entry.to)`)
  const feedTexts = () => evaluate(`${STORE('team')}.feed.filter((entry) => entry.type === 'message').map((entry) => entry.text)`)
  const resetFeed = () => evaluate(`${STORE('team')}.feed.splice(0)`)

  // Digita, envia com Enter e devolve o pedido capturado, as setas do feed e a legenda "Para X" da bolha do usuário.
  async function sendText(text) {
    const before = (await sentRequests()).length
    await resetFeed()
    await focus()
    await clear()
    await type(text)
    await press('Enter')
    const request = await waitUntil(async () => ((await sentRequests()).length > before ? (await sentRequests()).at(-1) : null), SEND_TIMEOUT_MS)
    if (request) await waitReply(request.to)
    await waitIdle()
    await sleep(SETTLE_MS)
    return { request, arrows: await feedArrows(), texts: await feedTexts(), caption: await lastCaption() }
  }

  return { focus, clear, type, press, replaceRange, menuNames, selectedName, field, highlighted, noAgentMenu, installRequestLog, sentRequests, errors, waitIdle, feedArrows, feedTexts, resetFeed, sendText, lastCaption, waitReply }
}
