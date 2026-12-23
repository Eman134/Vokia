// Primeiro acesso e tour guiado: boas-vindas, perfil, provedores e pronto; depois o tour nas telas reais, a criação do
// primeiro projeto pelo assistente e o pedido de teste. Uso (via onboarding-rodar.sh): node e2e/onboarding.cdp.mjs <pre|run|post|report> <fake>
// App Tauri real (banco novo e CLI falso); a entrada passa pelo mouse e pelo teclado do CDP.
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { BASE_PROJECT_FOLDER, createCdp, sleep, waitUntil } from './cdp-comum.mjs'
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
const DESKTOP = { width: 1440, height: 900 }
const SMALL = { width: 1024, height: 700 }
// Etapa → página e o que ela destaca. `null` = o cartão fica no canto.
const PROJECT_STEPS = [
  { id: 'pedido', page: 'work-hub', target: '[data-composer-drop-zone]' },
  { id: 'paginas', page: 'work-hub', target: '[data-testid="project-pages-island"]' },
  { id: 'agentes', page: 'agentes', target: '[data-testid="project-page-agentes"]' },
  { id: 'backlog', page: 'backlog', target: '[data-testid="project-page-backlog"]' },
  { id: 'canvas', page: 'canvas', target: '[data-testid="project-page-canvas"]' },
  { id: 'diff', page: 'diff', target: '[data-testid="project-page-diff"]' },
  { id: 'memoria', page: 'memoria', target: '[data-testid="topbar-project-memory"]' },
  { id: 'painel', page: 'work-hub', target: '[data-testid="topbar-panel-button"]' },
  { id: 'inbox', page: 'inbox', target: '[data-testid="sidebar-inbox"]' },
  { id: 'config', page: 'config', target: '[data-testid="sidebar-settings"]' },
]
const FULL_TOUR_LENGTH = PROJECT_STEPS.length + 2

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
  await click('onboarding-forward')

  for (const [text, label] of [['', 'vazio'], ['a', '1 caractere'], ['   ', 'só espaços'], [NAME_21, '21 caracteres']]) {
    await type(NAME_INPUT, text)
    check(`nome ${label} não deixa continuar`, (await h1()) === 'Como devemos te chamar?' && (await forwardDisabled()), await h1())
  }
  await type(NAME_INPUT, NAME)
  await click('onboarding-forward')
  check('sem foto escolhida não dá para continuar', (await h1()) === 'Escolha sua foto' && (await forwardDisabled()), await h1())
  await clickElement(`document.querySelector('button[aria-label="${AVATAR_LABEL}"]')`)
  await sleep(TYPE_MS)
  await click('onboarding-forward')
  const stored = (await invoke('get_settings')).ok
  check('nome e foto ficam gravados', stored.user_name === NAME && stored.user_avatar === JSON.stringify({ icone: 'estrela' }), stored)
  check('a etapa seguinte é a dos provedores', await waitFor(`Boolean(${byTestId('onboarding-providers-step')})`), await h1())
  await waitFor(`Boolean(${byTestId('provider-card-claude')})`)
  for (const viewport of [SMALL, DESKTOP]) {
    await setViewport(viewport)
    check(`${viewport.width}x${viewport.height}: a pílula de etapas não cobre o botão de continuar`, await evaluate(EXPOSED('onboarding-forward')))
    await screenshot(`provedores-${viewport.width}`)
  }
  const tools = await evaluate(`['topbar-show-rail', 'topbar-panel-button', 'topbar-files-button'].filter((id) => document.querySelector('[data-testid="' + id + '"]'))`)
  check('a barra do topo não oferece sidebar nem panel no onboarding', tools.length === 0, tools)
  await click('onboarding-forward')
  await waitFor(`Boolean(${byTestId('onboarding-overview')})`)
  check('"Pronto" usa o nome salvo e apresenta thread, projeto e páginas', (await h1()) === `Tudo pronto, ${NAME}` && (await evaluate(`${byTestId('onboarding-overview')}.children.length`)) === 3, await h1())
  check('sem projeto, "Pronto" também oferece criar o projeto', (await evaluate(`${byTestId('onboarding-leave')}.textContent.trim()`)) === 'Criar projeto agora')
  await screenshot('pronto')
}

async function tourWithoutProject() {
  await click('onboarding-forward')
  await checkStep({ id: 'inicio', page: 'work-hub', target: '[data-composer-drop-zone]' }, 'sem projeto')
  await screenshot('tour-inicio')
  await click('guided-tour-next')
  await checkStep({ id: 'sidebar', page: 'work-hub', target: '[data-testid="app-sidebar"]' }, 'sem projeto')
  await screenshot('tour-sidebar')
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
  await click('step-next')
  await click('step-create')
  const shown = await checkStep(PROJECT_STEPS[0], 'primeiro projeto')
  check('criar o primeiro projeto retoma o tour na conversa dele, na etapa 3', shown.text.includes(`Etapa 3 de ${FULL_TOUR_LENGTH}`) && (await evaluate(`${NAVIGATION}.conversationOpen`)), shown.text)
  await screenshot('tour-pedido')
}

async function sendTrialRequest() {
  await click('guided-tour-trial-run')
  const answered = await waitFor(`${byTestId('guided-tour-trial')}?.innerText.includes('A resposta está na conversa')`, TURN_TIMEOUT_MS)
  const messages = await evaluate(`${STORE('feed')}.feed.filter((entry) => entry.type === 'message').map(({ from, channelId, itemId, text }) => ({ from, channelId: channelId ?? null, itemId: itemId ?? null, text: text.slice(0, 60) }))`)
  check('o pedido de teste é respondido de verdade e o cartão avisa', answered && messages.some(({ from }) => from !== 'user'), { card: await evaluate(`${CARD}?.innerText`), messages })
  check('o pedido de teste fica na conversa do projeto, sem card nem outro canal', messages.every(({ channelId, itemId }) => !channelId && itemId === null), messages)
  await screenshot('tour-pedido-respondido')
}

async function walkProjectTour() {
  await click('guided-tour-next')
  await checkStep(PROJECT_STEPS[1], '1440x900')
  await screenshot('tour-paginas')
  await click('project-page-backlog')
  await checkStep(PROJECT_STEPS[3], 'página aberta pelo usuário')
  check('a etapa deixada para trás conta como vista', (await tourState()).seenPages.includes('paginas'), await tourState())
  await click('guided-tour-back')
  for (const [index, step] of PROJECT_STEPS.entries()) {
    if (index < 2) continue
    const small = index % 2 === 0
    await setViewport(small ? SMALL : DESKTOP)
    await checkStep(step, small ? '1024x700' : '1440x900')
    await screenshot(`tour-${step.id}`)
    await click('guided-tour-next')
  }
  await setViewport(DESKTOP)
  check('concluir encerra o tour e grava no banco', (await cardStep()) === null && (await tourState()).tourCompleted === true, await tourState())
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
  for (let step = 0; step < 4; step += 1) {
    await waitFor(`${byTestId('onboarding-forward')}.disabled === false`)
    await click('onboarding-forward')
  }
  await waitFor(`Boolean(${byTestId('onboarding-overview')})`)
  await evaluate(`document.querySelector('#app').__vue_app__.config.globalProperties.$i18n.locale = 'en-US'`)
  await sleep(SETTLE_MS)
  check('com projeto, "Pronto" oferece ir direto para o Work (em inglês)', (await evaluate(`${byTestId('onboarding-leave')}.textContent.trim()`)) === 'Go straight to Work')
  await click('onboarding-leave')
  const hint = await checkStep({ id: 'inicio', page: 'work-hub', target: '[data-composer-drop-zone]' }, 'dica avulsa em inglês')
  check('sem o tour, a página mostra a dica de primeira visita', hint.text.includes('First time here'), hint.text)
  await click('guided-tour-next')
  await click('sidebar-inbox')
  await click('sidebar-settings')
  await evaluate(`${NAVIGATION}.openHome()`)
  await sleep(SETTLE_MS)
  check('a dica já vista não reaparece ao voltar à página', (await cardStep()) === null, await cardStep())
  await click('sidebar-inbox')
  await click('guided-tour-skip')
  const skipped = await tourState()
  await click('sidebar-settings')
  check('pular encerra as dicas em todas as páginas e fica gravado', (await cardStep()) === null && skipped.skippedAll === true, skipped)
  check('a ordem das etapas vistas fica gravada', sameJson(skipped.seenPages, ['inicio']), skipped)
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
