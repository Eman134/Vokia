// A interface vista pelo usuário: acha o que está visível, clica com o mouse, digita com o teclado e navega entre telas.
import { readdirSync, readFileSync } from 'node:fs'
import { createComposer } from '../composer-comum.mjs'
import { sleep, waitUntil } from '../cdp-comum.mjs'
import { STORE } from '../store-acessor.mjs'

const LOCALE_DIR = new URL('../../src/i18n/locales/pt-BR/', import.meta.url)
const LABELS = Object.assign(
  {},
  ...readdirSync(LOCALE_DIR)
    .filter((file) => file.endsWith('.json'))
    .map((file) => JSON.parse(readFileSync(new URL(file, LOCALE_DIR), 'utf8'))),
)
const ELEMENT_TIMEOUT_MS = 15000
const PROBE_TIMEOUT_MS = 1500
const SETTLE_MS = 500
const MESSAGE_FIELD = testId('conversation-composer-field')
const ROOM_FIELD = testId('ephemeral-composer-field')
const roomRow = (roomId) => `${testId('sidebar-thread')}[data-thread-key="room:${roomId}"]`
const BAR_FORM = 'form'
const OVERLAY_DISMISS_LABELS = ['balloon.dismissAll', 'balloon.dismiss', 'usage.notice.wait']
export const TASK_DIALOG = '[role="dialog"]'

export function testId(id) {
  return `[data-testid="${id}"]`
}

export function label(path, params = {}) {
  const text = path.split('.').reduce((node, key) => node?.[key], LABELS)
  if (typeof text !== 'string') throw new Error(`texto de interface inexistente: ${path}`)
  return text.replace(/\{(\w+)\}/g, (_, name) => params[name])
}

const visibleJs = (selector) => `[...document.querySelectorAll(${JSON.stringify(selector)})].filter((element) => element.getClientRects().length > 0 && !element.disabled)`
const firstJs = (selector) => `${visibleJs(selector)}[0]`
const byTextJs = (scope, text) => `${visibleJs(`${scope} button`)}.find((button) => button.textContent.trim() === ${JSON.stringify(text)})`

export function createScreen(cdp) {
  const { evaluate, send, clickElement } = cdp
  const keyboard = createComposer(cdp)
  const covered = []

  const present = (elementJs) => evaluate(`Boolean(${elementJs})`)

  // Um clique durante a rolagem ou a animação cai em outro lugar: só vale com o elemento parado.
  async function waitStill(elementJs) {
    let previous = null
    return waitUntil(async () => {
      const box = await evaluate(`(() => { const box = ${elementJs}?.getBoundingClientRect(); return box ? [box.x, box.y].map(Math.round).join() : null })()`)
      const still = box !== null && box === previous
      previous = box
      return still
    }, ELEMENT_TIMEOUT_MS)
  }

  const coveringText = (elementJs) => evaluate(`(() => {
    const element = ${elementJs}
    if (!element) return null
    element.scrollIntoView({ block: 'center' })
    const box = element.getBoundingClientRect()
    const top = document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2)
    return !top || element.contains(top) || top.contains(element) ? null : (top.closest('section, article, aside, [role]') ?? top).innerText.slice(0, 120) || top.className
  })()`)

  // Aviso por cima do que se quer clicar: o usuário o dispensa, e a cobertura fica anotada para o relatório.
  async function uncover(elementJs, description) {
    const covering = await coveringText(elementJs)
    if (!covering) return
    covered.push({ target: description, covering })
    console.log(`COBERTO ${description} por: ${covering.replace(/\s+/g, ' ')}`)
    for (const text of OVERLAY_DISMISS_LABELS.map((path) => label(path))) {
      while ((await coveringText(elementJs)) && (await seesText('body', text))) {
        await clickElement(byTextJs('body', text))
        await sleep(SETTLE_MS)
      }
    }
  }

  async function requireOnScreen(elementJs, description, timeoutMs) {
    if (!(await waitUntil(() => present(elementJs), timeoutMs))) throw new Error(`não está na tela: ${description}`)
  }

  async function clickJs(elementJs, description, timeoutMs = ELEMENT_TIMEOUT_MS) {
    await requireOnScreen(elementJs, description, timeoutMs)
    await waitStill(elementJs)
    await uncover(elementJs, description)
    // Um redesenho no meio troca o elemento: espera o novo aparecer antes de clicar.
    await requireOnScreen(elementJs, description, timeoutMs)
    await waitStill(elementJs)
    await clickElement(elementJs)
    await sleep(SETTLE_MS)
  }

  const click = (selector) => clickJs(firstJs(selector), selector)
  const clickText = (scope, text) => clickJs(byTextJs(scope, text), `botão "${text}" em ${scope}`)
  const sees = (selector, timeoutMs = PROBE_TIMEOUT_MS) => waitUntil(() => present(firstJs(selector)), timeoutMs).then(Boolean)
  const seesText = (scope, text) => present(byTextJs(scope, text))
  const seesPressed = (scope, text) => evaluate(`${byTextJs(scope, text)}?.getAttribute('aria-pressed') === 'true'`)
  const read = (selector) => evaluate(`${firstJs(selector)}?.innerText ?? ''`)
  const pageText = () => evaluate('document.body.innerText')
  // Sem a barra lateral, onde o título de uma thread pode repetir o texto da mensagem.
  const contentText = () => evaluate(`document.body.innerText.replace(document.querySelector(${JSON.stringify(testId('app-sidebar'))})?.innerText ?? '', '')`)

  async function fill(selector, text) {
    await click(selector)
    await evaluate(`${firstJs(selector)}.select()`)
    await send('Input.insertText', { text })
    await sleep(SETTLE_MS)
  }

  async function closeDialogs() {
    while (await sees(TASK_DIALOG, 0)) {
      await evaluate(`${firstJs(TASK_DIALOG)}.focus()`)
      await keyboard.press('Escape')
      if (await sees(TASK_DIALOG, 0)) throw new Error('o diálogo não fechou com Escape')
    }
  }

  async function openPage(page) {
    await closeDialogs()
    if (!(await sees(testId(`project-page-${page}`)))) await click(testId('project-pages-expand'))
    // Clicar na página já aberta volta para o Work.
    if (!(await sees(`${testId(`project-page-${page}`)}[aria-pressed="true"]`, 0))) await click(testId(`project-page-${page}`))
  }

  // A barra lateral abre em "Todos os projetos", que não lista canais.
  async function showProjectChannels(projectName) {
    await click(testId('rail-project-switcher'))
    await clickJs(`${visibleJs(testId('sidebar-project-option'))}.find((option) => option.innerText.includes(${JSON.stringify(projectName)}))`, `projeto ${projectName}`)
    await click(testId('sidebar-tab-channels'))
  }

  async function openChannel(name) {
    await closeDialogs()
    if (await sees(testId('sidebar-tab-channels'))) await click(testId('sidebar-tab-channels'))
    await clickJs(`${visibleJs(testId('sidebar-channel'))}.find((row) => row.textContent.trim() === ${JSON.stringify(name)})`, `canal ${name}`)
    if (!(await sees(MESSAGE_FIELD, ELEMENT_TIMEOUT_MS))) throw new Error(`a conversa do canal ${name} não abriu`)
  }

  async function openCard(itemId) {
    await openPage('backlog')
    const card = `[data-card-id="${itemId}"] h3`
    if (!(await sees(card)) && (await sees(testId('done-collapsed-strip')))) await click(testId('done-collapsed-strip'))
    await click(card)
    if (await sees(TASK_DIALOG, ELEMENT_TIMEOUT_MS)) return
    // O usuário clicaria de novo; o clique perdido fica no log para não passar despercebido.
    const openId = await evaluate(`${STORE('backlog')}.openId`)
    console.log(`CLIQUE PERDIDO no card ${itemId} (openId: ${openId})`)
    await click(card)
    if (!(await sees(TASK_DIALOG, ELEMENT_TIMEOUT_MS))) throw new Error(`o card ${itemId} não abriu`)
  }

  async function openThread(itemId) {
    await openCard(itemId)
    await clickText(TASK_DIALOG, label('backlog.modal.openThread'))
    if (!(await sees(MESSAGE_FIELD, ELEMENT_TIMEOUT_MS))) throw new Error(`a thread de ${itemId} não abriu`)
  }

  async function sendFrom(field, text) {
    await fill(field, text)
    await keyboard.press('Enter')
    const sent = await waitUntil(() => evaluate(`${firstJs(field)}?.value === ''`), ELEMENT_TIMEOUT_MS)
    if (!sent) throw new Error(`a mensagem ficou no campo: ${text}`)
  }
  const sendMessage = (text) => sendFrom(MESSAGE_FIELD, text)
  const sendInRoom = (text) => sendFrom(ROOM_FIELD, text)

  // As threads avulsas ficam na aba Threads da barra lateral, em "Recentes".
  async function showThreads() {
    await closeDialogs()
    if (await sees(testId('sidebar-tab-threads'))) await click(testId('sidebar-tab-threads'))
  }

  async function startThread(projectName) {
    await showThreads()
    await click(testId('work-hub-new-thread'))
    await clickJs(`${visibleJs(`${testId('sidebar-new-thread-menu')} button`)}.find((row) => row.innerText.includes(${JSON.stringify(projectName)}))`, `nova thread em ${projectName}`)
    if (!(await sees(ROOM_FIELD, ELEMENT_TIMEOUT_MS))) throw new Error('a nova thread não abriu')
  }

  async function openRoom(roomId) {
    await showThreads()
    await click(roomRow(roomId))
    if (!(await sees(`${roomRow(roomId)}[aria-current="page"]`, ELEMENT_TIMEOUT_MS))) throw new Error(`a thread ${roomId} não abriu`)
  }

  async function openRoomMenu(roomId) {
    await showThreads()
    await click(`${roomRow(roomId)} + ${testId('work-hub-thread-actions-trigger')}`)
  }

  const roomTitle = (roomId) => read(roomRow(roomId))
  const seesRoom = (roomId) => sees(roomRow(roomId))

  // Fora da conversa quem recebe a mensagem é a barra flutuante, que só mostra o campo com o mouse em cima.
  async function sendFromBar(text) {
    await evaluate(`document.querySelector(${JSON.stringify(BAR_FORM)})?.dispatchEvent(new PointerEvent('pointerenter'))`)
    await keyboard.focus()
    await keyboard.clear()
    await keyboard.type(text)
    await keyboard.press('Enter')
  }

  async function screenshot() {
    const { data } = await send('Page.captureScreenshot', { format: 'png' })
    return Buffer.from(data, 'base64')
  }

  return { click, clickText, closeDialogs, contentText, covered, fill, openCard, openChannel, openPage, openRoom, openRoomMenu, openThread, pageText, read, roomTitle, screenshot, sees, seesPressed, seesRoom, seesText, sendFromBar, sendInRoom, sendMessage, showProjectChannels, startThread }
}
