// E2E do painel da conversa (Work). Uso (via conversa-painel-rodar.sh): node e2e/conversa-painel.cdp.mjs
// App Tauri real e banco isolado; mensagens semeadas direto na store do feed, gestos com mouse e teclado reais do CDP.
// Cobre título da tela, sugestões do feed vazio, confirmação de limpar, voltar ao fim, foco em mensagem e idioma ao vivo.
import { dismissCornerOverlays, selectBaseProject } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'

const OUT_DIR = process.env.OUT_DIR
const SETTLE_MS = 500
const SEEDED_MESSAGES = 60
const SEED_AGENT = 'kairo'
// Canal geral tem id 0: mensagem sem channelId fica fora dele.
const GENERAL_CHANNEL_ID = 0
const FOCUS_INDEX = 5
const GLOBALS_JS = `document.querySelector('#app').__vue_app__.config.globalProperties`
const I18N_JS = `${GLOBALS_JS}.$i18n`
const T_JS = `${GLOBALS_JS}.$t`
const STORE_JS = (id) => `${GLOBALS_JS}.$pinia._s.get('${id}')`
const FEED_JS = STORE_JS('feed')
const SCREEN_LABEL = `document.querySelector('[data-testid=conversation-screen]')?.textContent.trim() ?? null`
const CLEAR_DIALOG = `document.querySelector('[data-testid=confirm-open]')?.parentElement.querySelector('[role=dialog]')`
const SCROLLER = `document.querySelector('[data-testid=conversation-screen]').closest('section').querySelector('section.overflow-y-auto')`

const run = createVisualRun({
  outDir: OUT_DIR,
  resultPath: 'e2e/RESULTADO-conversa-painel.md',
  title: 'Painel da conversa · título, vazio, limpar, rolagem e idioma',
  scriptName: 'conversa-painel.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/conversa-painel-rodar.sh',
})
const { cdp, check, info, viewport, screenshot, sleep } = run
const { evaluate, send, clickElement } = cdp

const translate = (key, params = {}) => evaluate(`${T_JS}(${JSON.stringify(key)}, ${JSON.stringify(params)})`)
const exists = (js) => evaluate(`Boolean(${js})`)

async function pressEscape() {
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
  await sleep(SETTLE_MS)
}

async function clickAt(x, y) {
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1 })
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1 })
  await sleep(SETTLE_MS)
}

async function showScreen(screen) {
  await evaluate(`${FEED_JS}.showScreen(${JSON.stringify(screen)})`)
  await sleep(SETTLE_MS)
}

async function checkEmptyFeed() {
  await showScreen({ kind: 'all' })
  check('a tela "todos" mostra o rótulo traduzido no cabeçalho', (await evaluate(SCREEN_LABEL)) === (await translate('team.allScreenLabel')), await evaluate(SCREEN_LABEL))
  const suggestions = await evaluate(`document.querySelectorAll('[data-testid^=empty-suggestion-]').length`)
  check('o feed vazio oferece as quatro sugestões e o guia do fluxo', suggestions === 4 && (await exists(`document.querySelector('[data-testid=empty-feed-flow-guide]')`)), suggestions)
  const prompt = await translate('team.emptySuggestions.createCardPrompt')
  await clickElement(`document.querySelector('[data-testid=empty-suggestion-create-card]')`)
  await sleep(SETTLE_MS)
  check('a sugestão vira o rascunho do composer', await evaluate(`JSON.stringify(${STORE_JS('conversationDrafts')}.$state).includes(${JSON.stringify(prompt)})`), prompt)
  await screenshot('conversa-vazia')
}

async function seedMessages(projectId) {
  await evaluate(`(() => {
    const feed = ${FEED_JS}
    const start = Date.now() - ${SEEDED_MESSAGES} * 60000
    for (let index = 0; index < ${SEEDED_MESSAGES}; index += 1) {
      feed.feed.push({ type: 'message', from: ${JSON.stringify(SEED_AGENT)}, to: 'user', text: 'Mensagem semeada ' + index + '\\n\\nlinha extra para ocupar altura', time: start + index * 60000, projectId: ${projectId}, channelId: ${GENERAL_CHANNEL_ID} })
    }
  })()`)
  await showScreen({ kind: 'channel', channel: 'geral' })
  await sleep(SETTLE_MS * 2)
  return evaluate(`${FEED_JS}.feed.filter((entry) => entry.type === 'message').map((entry) => entry.time)`)
}

async function checkJumpToLatest() {
  const atEnd = () => evaluate(`(() => { const s = ${SCROLLER}; return s.scrollHeight - s.scrollTop - s.clientHeight < 40 })()`)
  check('a conversa abre colada no fim', await atEnd())
  await evaluate(`${SCROLLER}.scrollTop = 0; ${SCROLLER}.dispatchEvent(new Event('scroll'))`)
  await sleep(SETTLE_MS)
  info('rolagem depois de subir', await evaluate(`(() => { const s = ${SCROLLER}; return { top: s.scrollTop, height: s.scrollHeight, client: s.clientHeight, items: s.querySelectorAll('[data-message-key]').length } })()`))
  check('rolar para cima mostra o botão de voltar ao fim', await exists(`document.querySelector('[data-testid=jump-to-latest]')`))
  await dismissCornerOverlays(evaluate)
  await sleep(SETTLE_MS)
  info('alvo do clique no botão', await evaluate(`(() => { const b = document.querySelector('[data-testid=jump-to-latest]').getBoundingClientRect(); const hit = document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2); return { hit: hit?.closest('button')?.dataset.testid ?? hit?.tagName ?? null, history: ${FEED_JS}.currentHistoryHasMore, loading: ${FEED_JS}.currentHistoryLoading } })()`))
  await clickElement(`document.querySelector('[data-testid=jump-to-latest]')`)
  info('rolagem logo após o clique', await evaluate(`(() => { const s = ${SCROLLER}; return { top: s.scrollTop, height: s.scrollHeight, button: Boolean(document.querySelector('[data-testid=jump-to-latest]')) } })()`))
  await sleep(SETTLE_MS * 2)
  info('rolagem depois de voltar', await evaluate(`(() => { const s = ${SCROLLER}; return { top: s.scrollTop, height: s.scrollHeight, client: s.clientHeight, button: Boolean(document.querySelector('[data-testid=jump-to-latest]')) } })()`))
  check('o botão volta ao fim e some', (await atEnd()) && !(await exists(`document.querySelector('[data-testid=jump-to-latest]')`)))
}

async function checkMessageFocus(times) {
  const target = { time: times[FOCUS_INDEX], from: SEED_AGENT, text: '', channelId: GENERAL_CHANNEL_ID }
  await evaluate(`${STORE_JS('navigation')}.openMessage(${JSON.stringify(target)})`)
  await sleep(SETTLE_MS * 3)
  const key = `${target.time}:${target.from}`
  const state = await evaluate(`(() => {
    const element = document.querySelector('[data-message-key=${JSON.stringify(key)}]')
    if (!element) return null
    const box = element.getBoundingClientRect()
    return { highlighted: element.className.includes('ring-accent'), visible: box.top >= 0 && box.bottom <= window.innerHeight }
  })()`)
  check('abrir uma mensagem de fora rola até ela e a destaca', state?.highlighted && state.visible, state)
  await screenshot('conversa-mensagem-destacada')
}

// O ícone copia a referência curta; citada numa mensagem ou no compositor, ela vira um chip que leva à mensagem.
async function checkMessageReference(times, projectId) {
  const target = times[FOCUS_INDEX]
  const ref = `msg-${target.toString(36)}`
  const button = `document.querySelector('[data-message-key="${target}:${SEED_AGENT}"] [data-testid=message-copy-id-btn]')`
  const look = await evaluate(`(() => { const b = ${button}; return { text: b.innerText.trim(), icon: Boolean(b.querySelector('svg')), title: b.title } })()`)
  check('copiar o ID é só um ícone e a dica traz a referência curta', look.text === '' && look.icon && look.title.includes(ref), look)
  await evaluate(`navigator.clipboard.writeText = async (text) => { window.__copied = text }`)
  await evaluate(`${button}.click()`)
  await sleep(SETTLE_MS)
  check('o ícone copia a referência curta', (await evaluate('window.__copied')) === ref, await evaluate('window.__copied'))

  const text = `Veja ${ref}, a antiga msg-${target}-7 e \`${ref}\`, mas não msg-received`
  await evaluate(`${FEED_JS}.feed.push({ type: 'message', from: 'user', to: ${JSON.stringify(SEED_AGENT)}, text: ${JSON.stringify(text)}, time: Date.now(), projectId: ${projectId}, channelId: ${GENERAL_CHANNEL_ID} })`)
  await sleep(SETTLE_MS)
  await evaluate(`${SCROLLER}.scrollTop = ${SCROLLER}.scrollHeight`)
  await sleep(SETTLE_MS * 2)
  const chips = await evaluate(`[...document.querySelectorAll('[data-message-ref]')].map((chip) => ({ label: chip.innerText.trim(), time: Number(chip.dataset.messageRef), own: chip.className.includes('text-project-green') }))`)
  check('a referência na mensagem vira chip curto com cor própria', chips.length === 3 && chips.every((chip) => chip.label === ref && chip.time === target && chip.own), chips)

  await evaluate(`(() => { const field = document.querySelector('[data-testid=conversation-composer-field]'); field.value = 'sobre ${ref} aqui'; field.dispatchEvent(new Event('input', { bubbles: true })) })()`)
  await sleep(SETTLE_MS)
  const typed = await evaluate(`document.querySelector('[data-message-mention]')?.textContent ?? null`)
  check('no compositor a referência também vira chip', typed === ref, typed)
  await screenshot('conversa-referencia')
  await evaluate(`(() => { const field = document.querySelector('[data-testid=conversation-composer-field]'); field.value = ''; field.dispatchEvent(new Event('input', { bubbles: true })) })()`)

  await clickElement(`document.querySelector('[data-message-ref]')`)
  await sleep(SETTLE_MS * 3)
  const landed = await evaluate(`document.querySelector('[data-message-key="${target}:${SEED_AGENT}"]')?.className.includes('ring-accent') ?? false`)
  check('clicar no chip leva à mensagem e a destaca', landed)
}

async function checkClearPopup() {
  const label = await translate('team.clearConversation')
  await clickElement(`document.querySelector('[data-testid=confirm-open]')`)
  await sleep(SETTLE_MS)
  check('a lixeira abre a confirmação de limpar', await exists(CLEAR_DIALOG))
  await pressEscape()
  check('Esc fecha a confirmação e devolve o foco à lixeira', !(await exists(CLEAR_DIALOG)) && (await evaluate(`document.activeElement?.getAttribute('aria-label')`)) === label)
  await clickElement(`document.querySelector('[data-testid=confirm-open]')`)
  await sleep(SETTLE_MS)
  await clickAt(8, 8)
  check('clicar fora fecha a confirmação', !(await exists(CLEAR_DIALOG)))
  await clickElement(`document.querySelector('[data-testid=confirm-open]')`)
  await sleep(SETTLE_MS)
  await showScreen({ kind: 'all' })
  check('trocar de conversa fecha a confirmação', !(await exists(CLEAR_DIALOG)))
  await showScreen({ kind: 'channel', channel: 'geral' })
  await clickElement(`document.querySelector('[data-testid=confirm-open]')`)
  await sleep(SETTLE_MS)
  await clickElement(`document.querySelector('[data-testid=confirm-accept]')`)
  await sleep(SETTLE_MS * 2)
  const left = await evaluate(`${FEED_JS}.timeline.length`)
  check('confirmar limpa o fio da conversa', left === 0, left)
}

async function checkLiveLanguage() {
  await showScreen({ kind: 'all' })
  await evaluate(`${I18N_JS}.locale = 'en-US'`)
  await sleep(SETTLE_MS)
  const label = await evaluate(SCREEN_LABEL)
  const suggestion = await evaluate(`document.querySelector('[data-testid=empty-suggestion-create-card] span span')?.textContent.trim() ?? null`)
  check('título e sugestões trocam para inglês sem recarregar', label === 'All' && suggestion === (await translate('team.emptySuggestions.createCardTitle')), { label, suggestion })
  await screenshot('conversa-en-us')
  await evaluate(`${I18N_JS}.locale = 'pt-BR'`)
  await sleep(SETTLE_MS)
}

await cdp.connect()
await cdp.waitForAppMount()
await viewport(1600, 1000)
await sleep(SETTLE_MS)
await evaluate(`${I18N_JS}.locale = 'pt-BR'`)
await evaluate(`window.__errs = []; window.addEventListener('error', (e) => window.__errs.push(String(e.message))); window.addEventListener('unhandledrejection', (e) => window.__errs.push(String(e.reason)))`)
const project = await selectBaseProject(evaluate, { composer: false })
await sleep(SETTLE_MS)
await checkEmptyFeed()
const times = await seedMessages(project.id)
info('mensagens semeadas', times.length)
await checkJumpToLatest()
await checkMessageFocus(times)
await checkMessageReference(times, project.id)
await checkClearPopup()
await checkLiveLanguage()
const errors = await evaluate('window.__errs')
check('sem exceções não tratadas no WebView', errors.length === 0, errors)

cdp.close()
process.exit(run.report())
