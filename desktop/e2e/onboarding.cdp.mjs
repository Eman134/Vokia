// Primeiro acesso e tour guiado: boas-vindas, perfil, provedores e pronto; depois o tour nas telas reais, a criação do
// primeiro projeto pelo assistente e o pedido de teste. Uso (via onboarding-rodar.sh): node e2e/onboarding.cdp.mjs <pre|run|post|report> <fake>
// App Tauri real (banco novo e CLI falso); a entrada passa pelo mouse e pelo teclado do CDP.
import { existsSync, mkdirSync, statSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { BASE_PROJECT_FOLDER, createCdp, sleep, waitUntil, applyLanguage } from './cdp-comum.mjs'
import { createKit, sameJson } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-onboarding'
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2eonboarding'

const SETTLE_MS = 350
const TYPE_MS = 120
const STARTUP_TIMEOUT_MS = 60000
const UI_TIMEOUT_MS = 8000
const TURN_TIMEOUT_MS = 40000
const NAME = 'Léo'
const NAME_21 = 'abcdefghijklmnopqrstu'
const AVATAR_LABEL = 'Estrela'
const TOUR_SETTING = 'guided_tour_state'
// Perfil e provedores vêm antes de "Pronto".
const STEPS_BEFORE_READY = 2
const PRIMARY_CLI = 'antigravity'
const BACKUP_CLI = 'claude'
const DESKTOP = { width: 1440, height: 900 }
const SMALL = { width: 1024, height: 700 }
// Tamanho mínimo da janela em tauri.conf.json.
const NARROWEST = { width: 922, height: 720 }
// Etapa → página e o que ela destaca. `null` = o cartão fica no canto.
const PROJECT_STEPS = [
  { id: 'pedido', page: 'work-hub', target: '[data-composer-drop-zone]' },
  { id: 'backlog', page: 'backlog', target: '[data-testid="project-page-backlog"]' },
  { id: 'agentes', page: 'agentes', target: '[data-testid="project-page-agentes"]' },
  { id: 'canvas', page: 'canvas', target: '[data-testid="project-page-canvas"]' },
]
// Com projeto, a sequência é "inicio" seguida das etapas acima.
const FULL_TOUR_LENGTH = PROJECT_STEPS.length + 1
const stepCount = (index) => `Etapa ${index + 2} de ${FULL_TOUR_LENGTH}`

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-onboarding-fluxo.md',
  title: 'Primeiro acesso e tour guiado',
  scriptName: 'onboarding.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/onboarding-rodar.sh',
})
const { check, resetDataDir } = kit

const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { send, evaluate, invoke, clickElement, waitForAppMount, on } = cdp
const NAVIGATION = STORE('navigation')
const runtimeErrors = []

const byTestId = (id) => `document.querySelector('[data-testid="${id}"]')`
const NAME_INPUT = `document.querySelector('main input[aria-label="Seu nome"]')`
const PATH_INPUT = `[...document.querySelectorAll('label')].find((label) => label.textContent.includes('Pasta do projeto'))?.querySelector('input')`
// O que o clique acertaria no centro do botão é ele mesmo.
const EXPOSED = (id) => `(() => { const button = ${byTestId(id)}; const r = button.getBoundingClientRect(); return button.contains(document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2)) })()`
const CARD = byTestId('guided-tour-card')
const waitFor = (expression, timeout = UI_TIMEOUT_MS) => waitUntil(async () => ((await evaluate(expression)) ? true : null), timeout)
const page = () => evaluate(`${NAVIGATION}.page`)
const h1 = () => evaluate(`document.querySelector('main h1')?.textContent.trim() ?? null`)
const cardStep = () => evaluate(`${CARD}?.dataset.step ?? null`)
const waitStep = (id) => waitFor(`${CARD}?.dataset.step === '${id}'`)
const tourState = async () => JSON.parse((await invoke('get_settings')).ok[TOUR_SETTING] ?? 'null')
const forwardDisabled = () => evaluate(`${byTestId('onboarding-forward')}.disabled`)

async function click(id) {
  await waitFor(`Boolean(${byTestId(id)})`)
  await clickElement(byTestId(id))
  await sleep(SETTLE_MS)
}

async function type(input, text) {
  await evaluate(`(() => { const input = ${input}; input.focus(); input.select() })()`)
  if (text === '') {
    for (const kind of ['keyDown', 'keyUp']) await send('Input.dispatchKeyEvent', { type: kind, key: 'Backspace', code: 'Backspace', windowsVirtualKeyCode: 8 })
  } else {
    await send('Input.insertText', { text })
  }
  await sleep(TYPE_MS)
}

async function screenshot(name) {
  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  writeFileSync(join(OUT_DIR, `onboarding-${name}.png`), Buffer.from(data, 'base64'))
}

const setViewport = async (viewport) => {
  await send('Emulation.setDeviceMetricsOverride', { ...viewport, deviceScaleFactor: 1, mobile: false })
  await sleep(SETTLE_MS)
}

// Mede o cartão, o contorno e o alvo: dentro da janela, sem cobrir o alvo e com o contorno em volta dele.
const readTour = (target) =>
  evaluate(`(() => {
    const box = (element) => { if (!element) return null; const r = element.getBoundingClientRect(); return { left: r.left, top: r.top, right: r.right, bottom: r.bottom } }
    const visible = ${JSON.stringify(target)} === null ? null : [...document.querySelectorAll(${JSON.stringify(target ?? 'none')})].find((element) => element.getBoundingClientRect().width > 0)
    const card = box(${CARD}), aim = box(visible), ring = box(${byTestId('guided-tour-highlight')})
    return {
      card, aim, ring,
      inside: card.left >= 0 && card.top >= 0 && card.right <= innerWidth && card.bottom <= innerHeight,
      covers: aim !== null && card.left < aim.right && card.right > aim.left && card.top < aim.bottom && card.bottom > aim.top,
      framed: aim !== null && ring !== null && ring.left <= aim.left && ring.top <= aim.top && ring.right >= aim.right && ring.bottom >= aim.bottom,
      text: ${CARD}.innerText,
    }
  })()`)

async function checkStep(step, tag) {
  await waitStep(step.id)
  if (step.target) await waitFor(`Boolean(${byTestId('guided-tour-highlight')})`)
  await sleep(SETTLE_MS)
  const shown = await readTour(step.target)
  const at = await page()
  check(`${tag}: etapa "${step.id}" abre "${step.page}", com o cartão na janela${step.target ? ', o alvo contornado e descoberto' : ''}`, at === step.page && shown.inside && (step.target === null || (shown.framed && !shown.covers)), { at, ...shown })
  check(`${tag}: etapa "${step.id}" tem todos os textos traduzidos`, !shown.text.includes('onboarding.'), shown.text)
  return shown
}

async function firstAccess() {
  await waitFor(`Boolean(${byTestId('onboarding-forward')})`, STARTUP_TIMEOUT_MS)
  const subtitle = await evaluate(`document.querySelector('main h1 + p').textContent`)
  check('banco novo abre nas boas-vindas, que anunciam nome, foto e provedores', (await page()) === 'onboarding' && (await h1()) === 'Boas-vindas à Vokia' && ['três passos', 'nome', 'foto', 'provedores'].every((word) => subtitle.includes(word)), subtitle)
  check('no onboarding não há cartão do tour', (await cardStep()) === null)
  await screenshot('boas-vindas')

  // Com a foto já escolhida, só o nome inválido pode estar bloqueando.
  await type(NAME_INPUT, NAME)
  check('sem foto escolhida não dá para continuar', await forwardDisabled())
  await clickElement(`document.querySelector('button[aria-label="${AVATAR_LABEL}"]')`)
  await sleep(TYPE_MS)
  for (const [text, label] of [['', 'vazio'], ['a', '1 caractere'], ['   ', 'só espaços'], [NAME_21, '21 caracteres']]) {
    await type(NAME_INPUT, text)
    check(`nome ${label} não deixa continuar`, await forwardDisabled())
  }
  await type(NAME_INPUT, NAME)
  await click('onboarding-forward')
  await waitFor(`Boolean(${byTestId('onboarding-providers-step')})`)
  const stored = (await invoke('get_settings')).ok
  check('nome e foto ficam gravados', stored.user_name === NAME && stored.user_avatar === JSON.stringify({ icone: 'estrela' }), stored)
  check('a etapa seguinte é a dos provedores', await waitFor(`Boolean(${byTestId('onboarding-providers-step')})`), await h1())
  await waitFor(`Boolean(${byTestId('provider-card-claude')})`)
  for (const viewport of [SMALL, DESKTOP]) {
    await setViewport(viewport)
    check(`${viewport.width}x${viewport.height}: nada cobre o botão de continuar`, await evaluate(EXPOSED('onboarding-forward')))
    await screenshot(`provedores-${viewport.width}`)
  }
  const tools = await evaluate(`['topbar-show-rail', 'topbar-panel-button', 'topbar-files-button'].filter((id) => document.querySelector('[data-testid="' + id + '"]'))`)
  check('a barra do topo não oferece sidebar nem panel no onboarding', tools.length === 0, tools)
  check('o onboarding não mostra a pílula de etapas', !(await evaluate(`/Etapa [0-9]+ de [0-9]+/.test(document.body.innerText)`)))
  await checkModelsOf('claude', 'Claude', (model) => /haiku|sonnet|opus/.test(model))
  await checkModelsOf(PRIMARY_CLI, 'Gemini', (model) => model.startsWith('gemini'))
  await choosePrimaryAndBackup()
  await click('onboarding-forward')
  await waitFor(`Boolean(${byTestId('onboarding-overview')})`)
  await checkPrimarySaved()
  check('"Pronto" usa o nome salvo e apresenta thread, projeto e páginas', (await h1()) === `Tudo pronto, ${NAME}` && (await evaluate(`${byTestId('onboarding-overview')}.children.length`)) === 3, await h1())
  check('sem projeto, "Pronto" também oferece criar o projeto', (await evaluate(`${byTestId('onboarding-leave')}.textContent.trim()`)) === 'Criar projeto agora')
  await screenshot('pronto')
}

const TIER_INPUTS = `[...${byTestId('onboarding-agent-models')}.querySelectorAll('[data-tier] input')]`

async function checkModelsOf(cli, label, expected) {
  await click(`select-provider-${cli}`)
  await waitFor(`Boolean(${byTestId('onboarding-edit-models')})`)
  await screenshot(`modelos-${cli}`)
  await click('onboarding-edit-models')
  await waitFor(`${TIER_INPUTS}.length === 3`)
  const tiers = await evaluate(`${TIER_INPUTS}.map((input) => input.value)`)
  check(`${label}: os três níveis já vêm com modelos da própria família`, tiers.length === 3 && tiers.every(expected), tiers)
  await evaluate(`${TIER_INPUTS}[2].focus()`)
  await waitFor(`Boolean(document.querySelector('[role="listbox"] [role="option"]'))`)
  await sleep(SETTLE_MS)
  const list = await evaluate(`(() => { const list = document.querySelector('[role="listbox"]'); const box = list.getBoundingClientRect(); const field = ${TIER_INPUTS}[2].getBoundingClientRect(); return { options: list.querySelectorAll('[role="option"]').length, inside: box.left >= 0 && box.top >= 0 && box.right <= innerWidth && box.bottom <= innerHeight, apart: box.bottom <= field.top || box.top >= field.bottom, sideScroll: list.scrollWidth > list.clientWidth } })()`)
  check(`${label}: a lista de modelos abre com opções, dentro da janela e sem cobrir o campo`, list.options > 0 && list.inside && list.apart && !list.sideScroll, list)
  await screenshot(`lista-${cli}`)
  await evaluate(`${TIER_INPUTS}[2].blur()`)
  const sliders = await evaluate(`${byTestId('onboarding-agent-models')}.querySelectorAll('[data-tier-effort] [role="slider"]').length`)
  check(`${label}: cada nível tem o controle de esforço`, sliders === 3, sliders)
  await click('onboarding-edit-models')
}

// O principal escolhido não é o primeiro da lista: a tela que caísse no "primeiro instalado" mostraria o Claude.
async function choosePrimaryAndBackup() {
  await click(`select-provider-${PRIMARY_CLI}`)
  await waitFor(`Boolean(${byTestId(`onboarding-add-fallback-${BACKUP_CLI}`)})`)
  check('a cadeia ao lado começa só com o principal', sameJson(await chainOrder(), [PRIMARY_CLI]), await chainOrder())
  await click(`onboarding-add-fallback-${BACKUP_CLI}`)
  check('o fallback escolhido aparece abaixo do principal', sameJson(await chainOrder(), [PRIMARY_CLI, BACKUP_CLI]), await chainOrder())
  await checkSecondFallback()
  await checkFallbackEffort()
  for (const viewport of [NARROWEST, DESKTOP]) {
    await setViewport(viewport)
    const layout = await evaluate(`(() => { const chain = ${byTestId('onboarding-fallback-chain')}.getBoundingClientRect(); const card = document.querySelector('main').getBoundingClientRect(); return { inside: card.left >= 0 && chain.right <= innerWidth && chain.top >= 0 && chain.bottom <= innerHeight, apart: chain.left >= card.right } })()`)
    check(`${viewport.width}x${viewport.height}: a cadeia fica ao lado do cartão, dentro da janela`, layout.inside && layout.apart, layout)
    await screenshot(`fallbacks-${viewport.width}`)
  }
}

const chainOrder = () => evaluate(`[...${byTestId('onboarding-fallback-chain')}.querySelectorAll('[data-chain-provider]')].map((link) => link.dataset.chainProvider)`)

const EDIT_DIALOG = byTestId('provider-edit-dialog')

// Clica na ponta direita do trilho, como quem arrasta até o maior esforço.
async function dragEffortToEnd(slider) {
  const box = await evaluate(`(() => { const r = ${slider}.getBoundingClientRect(); return { left: r.left + 4, right: r.right - 2, y: r.top + r.height / 2 } })()`)
  const mouse = (type, x) => send('Input.dispatchMouseEvent', { type, x, y: box.y, button: 'left', buttons: type === 'mouseReleased' ? 0 : 1, clickCount: 1 })
  await mouse('mousePressed', box.left)
  await mouse('mouseMoved', (box.left + box.right) / 2)
  await mouse('mouseMoved', box.right)
  await mouse('mouseReleased', box.right)
  await sleep(SETTLE_MS)
}

async function checkFallbackEffort() {
  await click(`onboarding-edit-fallback-${BACKUP_CLI}`)
  await waitFor(`Boolean(${EDIT_DIALOG})`)
  const slider = `${EDIT_DIALOG}.querySelector('[data-tier-effort="advanced"] [role="slider"]')`
  await waitFor(`Boolean(${slider})`)
  await dragEffortToEnd(slider)
  check('arrastar o esforço do nível avançado vai até o máximo', (await evaluate(`${slider}.getAttribute('aria-valuenow') === ${slider}.getAttribute('aria-valuemax')`)))
  await screenshot('esforco-fallback')
  await clickElement(byTestId('provider-edit-save'))
  await waitFor(`${EDIT_DIALOG} === null`)
  const saved = (await invoke('list_providers')).ok.find(({ id }) => id === BACKUP_CLI).tierEfforts
  check('o esforço padrão do fallback fica gravado por nível', saved?.advanced === 'max' && Boolean(saved.basic) && Boolean(saved.intermediate), saved)
}

// O segundo fallback depende de haver um terceiro CLI instalado na máquina.
async function checkSecondFallback() {
  const second = await evaluate(`document.querySelector('[data-testid^="onboarding-add-fallback-"]')?.dataset.testid.replace('onboarding-add-fallback-', '') ?? null`)
  if (second === null) return
  await click(`onboarding-add-fallback-${second}`)
  check('o segundo fallback entra no fim da cadeia', sameJson(await chainOrder(), [PRIMARY_CLI, BACKUP_CLI, second]), await chainOrder())
  await screenshot('fallbacks-dois')
  await click(`select-provider-${second}`)
  check('promover um fallback a principal o tira dos fallbacks', sameJson(await chainOrder(), [second, BACKUP_CLI]), await chainOrder())
  await click(`select-provider-${PRIMARY_CLI}`)
  await click(`onboarding-add-fallback-${second}`)
  await click(`onboarding-remove-fallback-${second}`)
  check('remover um fallback o tira da cadeia', sameJson(await chainOrder(), [PRIMARY_CLI, BACKUP_CLI]), await chainOrder())
}

async function checkPrimarySaved() {
  const settings = (await invoke('get_settings')).ok
  const saved = { primary: JSON.parse(settings.active_llm).cli, backup: JSON.parse(settings.llm_fallback).chain.map(({ cli }) => cli) }
  check('o principal e o backup do onboarding ficam gravados', saved.primary === PRIMARY_CLI && sameJson(saved.backup, [BACKUP_CLI]), saved)
  const draftProvider = await evaluate(`${STORE('workHub')}.draftRoom.providerId`)
  check('a nova thread nasce no provedor principal, sem reabrir o app', draftProvider === PRIMARY_CLI, draftProvider)
}

async function checkClaudeModelsInThreadPicker() {
  await click('thread-target-trigger')
  await clickElement(`${byTestId('thread-target-popover')}.querySelector('button[title="Claude Code"]')`)
  const listed = await waitFor(`${byTestId('thread-target-popover')}.innerText.toLowerCase().includes('sonnet')`)
  check('o seletor da thread lista os modelos do Claude descobertos na abertura', listed, await evaluate(`${byTestId('thread-target-popover')}.innerText`))
  await screenshot('modelos-claude')
  await clickElement(byTestId('thread-target-trigger'))
  await sleep(SETTLE_MS)
}

async function checkProviderQueue() {
  await click('sidebar-settings')
  await clickElement(`[...${byTestId('settings-modal')}.querySelectorAll('nav button')].find((button) => button.textContent.trim() === 'Provedores')`)
  await waitFor(`Boolean(${byTestId(`provider-queue-row-${PRIMARY_CLI}`)})`)
  const rows = await evaluate(`[...document.querySelectorAll('[data-testid^="provider-queue-row-"]')].map((row) => ({ cli: row.dataset.testid.replace('provider-queue-row-', ''), text: row.innerText }))`)
  check('Configurações mostra o principal e o backup escolhidos, nessa ordem', sameJson(rows.map(({ cli }) => cli), [PRIMARY_CLI, BACKUP_CLI]), rows)
  check('o Claude aparece com um modelo em cada nível', ['haiku', 'sonnet', 'opus'].every((model) => rows[1]?.text.includes(model)), rows[1])
  await screenshot('fila-provedores')
  await evaluate(`${NAVIGATION}.closeSettings()`)
  // Gravar o principal relê as configurações: o backup escolhido na mesma troca não pode voltar ao anterior.
  await evaluate(`${STORE('activeLlm')}.saveQueue(['${BACKUP_CLI}', '${PRIMARY_CLI}'])`)
  await sleep(SETTLE_MS)
  const shownBackup = await evaluate(`${STORE('activeLlm')}.fallback.chain.map(({ cli }) => cli)`)
  const savedBackup = JSON.parse((await invoke('get_settings')).ok.llm_fallback).chain.map(({ cli }) => cli)
  check('trocar o principal com o backup mantém o backup novo na tela e no banco', sameJson(shownBackup, [PRIMARY_CLI]) && sameJson(savedBackup, [PRIMARY_CLI]), { shownBackup, savedBackup })
  // O resto do roteiro conversa com o Claude falso; o provedor real não pode ser chamado.
  await evaluate(`${STORE('activeLlm')}.saveQueue(['${BACKUP_CLI}'])`)
  await sleep(SETTLE_MS)
}

async function tourWithoutProject() {
  await click('onboarding-forward')
  await checkStep({ id: 'inicio', page: 'work-hub', target: '[data-composer-drop-zone]' }, 'sem projeto')
  await checkClaudeModelsInThreadPicker()
  await screenshot('tour-inicio')
  await checkProviderQueue()
  await sendThreadTrial()
  await click('guided-tour-next')
  await checkStep({ id: 'novo-projeto', page: 'novo-projeto', target: null }, 'sem projeto')
  await click('guided-tour-back')
  check('"Voltar" retorna à etapa anterior', (await cardStep()) === 'inicio', await cardStep())
  // O contorno não bloqueia a tela: usar o botão real da sidebar leva o tour junto.
  await click('sidebar-new-project')
  await checkStep({ id: 'novo-projeto', page: 'novo-projeto', target: null }, 'sem projeto')
  await screenshot('tour-novo-projeto')
  const wizardExposed = await evaluate(EXPOSED('step-choose'))
  await setViewport(SMALL)
  check('o cartão não cobre o botão do assistente de projeto', wizardExposed && (await evaluate(EXPOSED('step-choose'))))
  await setViewport(DESKTOP)
  // Só prova algo quando a máquina tem CLI desatualizado; sem isso o aviso não existiria mesmo.
  const updatePending = await evaluate(`${STORE('providers')}.showUpdatePopup`)
  check(`o aviso de atualização dos CLIs espera o tour (${updatePending ? 'havia aviso pendente' : 'sem aviso pendente nesta máquina'})`, await evaluate(`${byTestId('provider-update-popup')} === null`))
  await evaluate(`${STORE('providers')}.dismissUpdatePopup()`)
  await click('guided-tour-next')
  check('concluir a parte sem projeto fecha o cartão sem encerrar o tour', (await cardStep()) === null && (await tourState()).tourCompleted === false, await tourState())
}

async function createFirstProject() {
  mkdirSync(BASE_PROJECT_FOLDER, { recursive: true })
  await type(PATH_INPUT, BASE_PROJECT_FOLDER)
  await click('step-choose')
  await waitFor(`Boolean(${byTestId('wizard-execution-mode')})`)
  for (const [language, text] of [['en-US', 'Flow, agent, and role setup'], ['pt-BR', 'Setup de flows, agentes e roles']]) {
    await applyLanguage(evaluate, language)
    await sleep(SETTLE_MS)
    const wizard = await evaluate(`${byTestId('step-next')}.parentElement.parentElement.innerText`)
    check(`${language}: a configuração do time no assistente está traduzida`, wizard.includes(text) && !wizard.includes('projects.wizard'), wizard)
    await screenshot(`assistente-time-${language}`)
  }
  await click('step-next')
  await click('step-create')
  const shown = await checkStep(PROJECT_STEPS[0], 'primeiro projeto')
  check('criar o primeiro projeto retoma o tour na conversa dele, na etapa 2', shown.text.includes(stepCount(0)) && (await evaluate(`${NAVIGATION}.conversationOpen`)), shown.text)
  await screenshot('tour-pedido')
}

async function runTrial() {
  await click('guided-tour-trial-run')
  return waitFor(`${byTestId('guided-tour-trial')}?.innerText.includes('A resposta está na conversa')`, TURN_TIMEOUT_MS)
}

const trialPrompt = () => evaluate(`${byTestId('guided-tour-trial')}.querySelector('p').textContent.trim().slice(1, -1)`)

const FAKE_CLI_LOG = join(process.env.FAKE_CLAUDE_DIR ?? join(OUT_DIR, 'fake'), 'fake-log.jsonl')
const fakeCliLogSize = () => (existsSync(FAKE_CLI_LOG) ? statSync(FAKE_CLI_LOG).size : 0)

async function sendThreadTrial() {
  const prompt = await trialPrompt()
  const logSize = fakeCliLogSize()
  const answered = await runTrial()
  // Sem o CLI falso no PATH, os próximos pedidos gastariam a assinatura de quem roda o roteiro.
  if (fakeCliLogSize() === logSize) throw new Error('o pedido não passou pelo CLI falso')
  const thread = await evaluate(`(() => {
    const view = ${NAVIGATION}.workView
    const messages = ${STORE('ephemeral')}.messagesByRoom[view.roomId] ?? []
    return { view: view.kind, texts: messages.map(({ text }) => text) }
  })()`)
  check('"Enviar pedido" na tela inicial abre uma thread com o pedido e a resposta', answered && thread.view === 'room' && thread.texts[0] === prompt && thread.texts.length > 1, { prompt, ...thread })
  check('o cartão da etapa continua aberto depois do envio', (await cardStep()) === 'inicio', await cardStep())
  await screenshot('tour-inicio-respondido')
}

async function sendPageTrial(step) {
  const prompt = await trialPrompt()
  const answered = await runTrial()
  const sent = await evaluate(`${STORE('feed')}.feed.filter((entry) => entry.type === 'message' && entry.from === 'user').map(({ text, channelId, itemId }) => ({ text, channelId: channelId ?? null, itemId: itemId ?? null }))`)
  const own = sent.filter(({ text }) => text === prompt)
  check(`o pedido da etapa "${step.id}" é respondido e fica só no #geral`, answered && own.length === 1 && !own[0].channelId && own[0].itemId === null, { prompt, sent })
  check(`enviar o pedido da etapa "${step.id}" não tira o usuário da página`, (await page()) === step.page && (await cardStep()) === step.id)
  await screenshot(`tour-${step.id}-respondido`)
}

async function sendTrialRequest() {
  const answered = await runTrial()
  const messages = await evaluate(`${STORE('feed')}.feed.filter((entry) => entry.type === 'message').map(({ from, channelId, itemId, text }) => ({ from, channelId: channelId ?? null, itemId: itemId ?? null, text: text.slice(0, 60) }))`)
  check('o pedido de teste é respondido de verdade e o cartão avisa', answered && messages.some(({ from }) => from !== 'user'), { card: await evaluate(`${CARD}?.innerText`), messages })
  check('o pedido de teste fica na conversa do projeto, sem card nem outro canal', messages.every(({ channelId, itemId }) => !channelId && itemId === null), messages)
  await screenshot('tour-pedido-respondido')
}

async function walkProjectTour() {
  await click('project-page-backlog')
  await checkStep(PROJECT_STEPS[1], 'página aberta pelo usuário')
  check('a etapa deixada para trás conta como vista', (await tourState()).seenPages.includes('pedido'), await tourState())
  await click('guided-tour-back')
  await checkStep(PROJECT_STEPS[0], '"Voltar" a partir das Tasks')
  await click('guided-tour-next')
  for (const [index, step] of PROJECT_STEPS.entries()) {
    if (index === 0) continue
    const small = index % 2 === 0
    await setViewport(small ? SMALL : DESKTOP)
    const shown = await checkStep(step, small ? '1024x700' : '1440x900')
    const button = index === PROJECT_STEPS.length - 1 ? 'Concluir' : 'Próximo'
    check(`etapa "${step.id}" mostra a contagem e o botão "${button}"`, shown.text.includes(stepCount(index)) && shown.text.includes(button), shown.text)
    await screenshot(`tour-${step.id}`)
    if (await evaluate(`Boolean(${byTestId('guided-tour-trial')})`)) await sendPageTrial(step)
    await click('guided-tour-next')
  }
  await setViewport(DESKTOP)
  check('concluir encerra o tour e grava no banco', (await cardStep()) === null && (await tourState()).tourCompleted === true, await tourState())
}

// As dicas que pedem uma ação na interface têm um botão que a executa.
async function checkHintButtons() {
  await checkStep({ id: 'sidebar', page: 'work-hub', target: '[data-testid="app-sidebar"]' }, 'dica com botão')
  await click('guided-tour-open')
  check('o botão da dica da sidebar abre o menu "Nova thread"', await evaluate(`Boolean(${byTestId('sidebar-new-thread-menu')})`))
  await screenshot('dica-sidebar')
  await click('guided-tour-next')

  await evaluate(`${NAVIGATION}.openConversation()`)
  await checkStep(PROJECT_STEPS[0], 'dica na conversa')
  await click('guided-tour-next')
  await waitStep('paginas')
  await screenshot('dica-paginas')
  await click('guided-tour-open')
  check('o botão da dica das páginas abre as Tasks, com a dica delas', (await page()) === 'backlog' && (await cardStep()) === 'backlog', await cardStep())

  await evaluate(`${NAVIGATION}.openConversation()`)
  await waitStep('painel')
  const panelOpen = () => evaluate(`${byTestId('topbar-panel-button')}.getAttribute('aria-pressed') === 'true'`)
  if (await panelOpen()) await click('topbar-panel-button')
  await click('guided-tour-open')
  check('o botão da dica do panel abre o panel', await panelOpen())
  await click('guided-tour-open')
  check('com o panel aberto, o botão não o fecha', await panelOpen())
  await screenshot('dica-painel')
  await click('guided-tour-next')
}

async function reviewOnboarding() {
  await evaluate('location.reload()')
  await sleep(SETTLE_MS * 3)
  await waitForAppMount()
  await waitFor(`Boolean(${byTestId('app-sidebar')})`)
  await sleep(SETTLE_MS)
  check('depois de concluído, reabrir o app não mostra o tour', (await cardStep()) === null && (await page()) === 'work-hub', await cardStep())
  await click('sidebar-settings')
  const review = `[...document.querySelectorAll('button')].find((button) => button.textContent.trim() === 'Rever o onboarding')`
  await waitFor(`Boolean(${review})`)
  await clickElement(review)
  await waitFor(`Boolean(${byTestId('onboarding-forward')})`)
  check('"Rever o onboarding" recomeça das boas-vindas', (await h1()) === 'Boas-vindas à Vokia', await h1())
  for (let step = 0; step < STEPS_BEFORE_READY; step += 1) {
    await waitFor(`${byTestId('onboarding-forward')}.disabled === false`)
    await click('onboarding-forward')
  }
  await waitFor(`Boolean(${byTestId('onboarding-overview')})`)
  await applyLanguage(evaluate, 'en-US')
  await sleep(SETTLE_MS)
  check('com projeto, "Pronto" oferece ir direto para o Work (em inglês)', (await evaluate(`${byTestId('onboarding-leave')}.textContent.trim()`)) === 'Go straight to Work')
  await click('onboarding-leave')
  const hint = await checkStep({ id: 'inicio', page: 'work-hub', target: '[data-composer-drop-zone]' }, 'dica avulsa em inglês')
  check('sem o tour, a página mostra a dica de primeira visita', hint.text.includes('First time here'), hint.text)
  await click('guided-tour-next')
  await checkHintButtons()
  await evaluate(`${NAVIGATION}.goTo('inbox')`)
  await sleep(SETTLE_MS)
  await evaluate(`${NAVIGATION}.openHome()`)
  await sleep(SETTLE_MS)
  check('a dica já vista não reaparece ao voltar à página', (await cardStep()) === null, await cardStep())
  await click('sidebar-inbox')
  await click('guided-tour-skip')
  const skipped = await tourState()
  await click('sidebar-settings')
  check('pular encerra as dicas em todas as páginas e fica gravado', (await cardStep()) === null && skipped.skippedAll === true, skipped)
  check('a ordem das etapas vistas fica gravada', sameJson(skipped.seenPages, ['inicio', 'sidebar', 'pedido', 'paginas', 'painel']), skipped)
}

async function run() {
  mkdirSync(OUT_DIR, { recursive: true })
  await send('Runtime.enable')
  on('Runtime.exceptionThrown', (params) => runtimeErrors.push(params.exceptionDetails.exception?.description ?? params.exceptionDetails.text))
  await setViewport(DESKTOP)
  await firstAccess()
  await tourWithoutProject()
  await createFirstProject()
  await sendTrialRequest()
  await walkProjectTour()
  await reviewOnboarding()
  check('nenhuma exceção de execução na página durante o fluxo', runtimeErrors.length === 0, runtimeErrors)
}

async function main() {
  if (MODE === 'report') return kit.report()
  if (MODE === 'restore' || MODE === 'post') return
  if (MODE === 'pre') return resetDataDir()
  await cdp.connect()
  try {
    await waitForAppMount()
    await sleep(SETTLE_MS * 2)
    await run()
  } catch (error) {
    await screenshot('falha')
    throw error
  } finally {
    cdp.close()
  }
}

main().catch((error) => {
  check(`erro de execução na fase ${MODE}`, false, String(error.stack ?? error))
  process.exitCode = 1
})
