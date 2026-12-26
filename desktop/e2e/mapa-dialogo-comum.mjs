// Apoio dos E2E que abrem o diálogo "Novo agente" pelo Mapa do time no app real: navegação, abertura, teclas e campos.
import { selectBaseProject, sleep, waitUntil } from './cdp-comum.mjs'
import { STORE } from './composer-comum.mjs'

const SETTLE_MS = 400
const OPEN_TIMEOUT_MS = 5000
export const DIALOG = '[role="dialog"]'
export const SHIFT = 8
const KEYS = { Enter: { vk: 13, text: '\r' }, Escape: { vk: 27 }, ArrowRight: { vk: 39 }, ArrowLeft: { vk: 37 }, Tab: { vk: 9 } }

export const BUTTON_BY_TEXT = (scope, text) => `[...document.querySelectorAll('${scope} button')].find((button) => button.textContent.trim() === ${JSON.stringify(text)})`
export const HEADER_ADD = BUTTON_BY_TEXT('header', '+ Agente')
export const CELL_ADD = BUTTON_BY_TEXT('section[aria-label="Mapa"]', '+ agente')

export function createMapDialog(cdp) {
  const { evaluate, send, clickElement } = cdp
  const dialogOpen = () => evaluate(`document.querySelector('${DIALOG}') !== null`)

  async function key(name, modifiers = 0) {
    const { vk, text } = KEYS[name]
    await send('Input.dispatchKeyEvent', { type: 'keyDown', key: name, code: name, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk, text, modifiers })
    await send('Input.dispatchKeyEvent', { type: 'keyUp', key: name, code: name, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk, modifiers })
    await sleep(SETTLE_MS)
  }
  // Foca o campo de texto de índice `index` dentro de `scope`, limpa e digita.
  async function setField(index, value, scope = DIALOG) {
    await evaluate(`(() => { const input = document.querySelectorAll('${scope} input')[${index}]; input.focus(); input.value = ''; input.dispatchEvent(new Event('input', { bubbles: true })) })()`)
    if (value !== '') await send('Input.insertText', { text: value })
    await sleep(SETTLE_MS / 2)
  }
  // O trilho só libera o Mapa do time com projeto selecionado; a store de projetos precisa recarregar depois do select.
  async function prepare() {
    await selectBaseProject(evaluate)
    await evaluate(`${STORE('projects')}.load()`)
    await sleep(SETTLE_MS)
  }
  async function openMap() {
    await evaluate(`${STORE('navigation')}.openConversation()`)
    await sleep(SETTLE_MS)
    await clickElement(`[...document.querySelectorAll('button')].find((button) => button.getAttribute('aria-label') === 'Mapa do time')`)
    await waitUntil(() => evaluate(`Boolean(document.querySelector('section[aria-label="Mapa"]'))`), 8000)
    await sleep(SETTLE_MS)
  }
  async function openFrom(buttonJs) {
    await clickElement(buttonJs)
    await waitUntil(() => dialogOpen(), OPEN_TIMEOUT_MS)
    await sleep(SETTLE_MS)
  }
  const waitClosed = async () => (await waitUntil(async () => ((await dialogOpen()) ? null : true), OPEN_TIMEOUT_MS)) === true
  const closeWithEscape = () => key('Escape')
  const activeText = () => evaluate(`document.activeElement?.textContent.trim() ?? null`)

  return { key, setField, prepare, openMap, openFrom, waitClosed, closeWithEscape, activeText, dialogOpen }
}
