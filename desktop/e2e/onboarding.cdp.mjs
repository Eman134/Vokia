// Fluxo do onboarding: Boas-vindas, Nome, Foto e Pronto. Uso (via onboarding-rodar.sh): node e2e/onboarding.cdp.mjs <pre|run|post|report> <fake>
// App Tauri real (banco novo e CLI falso); a entrada passa pelo mouse e pelo teclado do CDP. O perfil em si (diálogo, Configurações) fica em perfil.cdp.mjs.
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { createCdp, sleep, waitUntil, selectBaseProject } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-onboarding'
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2eonboarding'

const SETTLE_MS = 400
const TYPE_MS = 120
const UI_TIMEOUT_MS = 8000
const COLUMN_WIDTH = 600
const NAME = 'Léo'
const NAME_21 = 'abcdefghijklmnopqrstu'
const SAMPLE_LABEL = 'dados de exemplo'
const SKIP_LABEL = 'Pular e ir para o fim'
const BACK_LABEL = 'Voltar'
const FINISH_LABEL = 'Abrir o mapa do time'
const VIEWPORTS = [
  { width: 1440, height: 900 },
  { width: 1200, height: 780 },
]
const STEPS = [
  { id: 'boas-vindas', title: 'Boas-vindas à Vokia', forward: 'Começar', skip: true, back: false },
  { id: 'nome', title: 'Como devemos te chamar?', forward: 'Continuar', skip: true, back: true },
  { id: 'foto', title: 'Escolha sua foto', forward: 'Continuar', skip: true, back: true },
  { id: 'pronto', title: `Tudo pronto, ${NAME}`, forward: FINISH_LABEL, skip: false, back: true },
]
const BARE_DONE_TITLE = 'Tudo pronto'
const EVIDENCE_PREFIX = 'onboarding'

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-onboarding-fluxo.md',
  title: 'Fluxo do onboarding (Boas-vindas, Nome, Foto, Pronto)',
  scriptName: 'onboarding.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/onboarding-rodar.sh',
})
const { check, resetDataDir } = kit

const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { send, evaluate, invoke, clickElement, waitForAppMount, on } = cdp
const NAVIGATION = STORE('navigation')
const runtimeErrors = []

const NAME_INPUT = `document.querySelector('input[aria-label="Seu nome"]')`
const DIALOG = `document.querySelector('[data-testid="profile-dialog"]')`
const waitFor = (expression, timeout = UI_TIMEOUT_MS) => waitUntil(async () => ((await evaluate(expression)) ? true : null), timeout)
const settings = async () => (await invoke('get_settings')).ok
const buttonJs = (text) => `[...document.querySelectorAll('button')].find((button) => button.textContent.trim().startsWith(${JSON.stringify(text)}))`
const buttonState = (text) => evaluate(`(() => { const button = ${buttonJs(text)}; return button ? { disabled: button.disabled } : null })()`)
const click = async (text) => {
  await clickElement(buttonJs(text))
  await sleep(SETTLE_MS)
}
const h1 = () => evaluate(`document.querySelector('h1')?.textContent.trim() ?? null`)
const openOnboarding = async () => {
  await evaluate(`${NAVIGATION}.goTo('onboarding')`)
  await waitFor(`document.querySelector('h1')?.textContent.trim() === ${JSON.stringify(STEPS[0].title)}`)
  await sleep(SETTLE_MS)
}

async function typeName(text) {
  await evaluate(`(() => { const input = ${NAME_INPUT}; input.focus(); input.select() })()`)
  if (text === '') {
    for (const type of ['keyDown', 'keyUp']) await send('Input.dispatchKeyEvent', { type, key: 'Backspace', code: 'Backspace', windowsVirtualKeyCode: 8 })
  } else {
    await send('Input.insertText', { text })
  }
  await sleep(TYPE_MS)
}

const readScreen = () =>
  evaluate(`(() => {
    const main = document.querySelector('main')
    const root = document.documentElement
    return {
      title: main.querySelector('h1')?.textContent.trim() ?? null,
      subtitle: main.querySelector('h1 + p')?.textContent.trim() ?? null,
      text: main.innerText,
      labels: [...main.querySelectorAll('button')].map((button) => button.textContent.trim()),
      width: main.getBoundingClientRect().width,
      scrollWidth: root.scrollWidth,
      innerWidth: window.innerWidth,
      skip: [...document.querySelectorAll('button')].some((button) => button.textContent.trim().startsWith(${JSON.stringify(SKIP_LABEL)})),
    }
  })()`)

async function checkStep(step, tag) {
  const screen = await readScreen()
  const state = await buttonState(step.forward)
  check(`${tag}: ${step.id} → título "${step.title}", botão "${step.forward}" habilitado, ${step.back ? '"Voltar" presente' : 'sem "Voltar"'}, ${step.skip ? 'com' : 'sem'} "Pular"`, screen.title === step.title && state?.disabled === false && screen.labels.includes(BACK_LABEL) === step.back && screen.skip === step.skip, { title: screen.title, state, labels: screen.labels, skip: screen.skip })
  check(`${tag}: ${step.id} sem marcador "${SAMPLE_LABEL}", coluna ≤ ${COLUMN_WIDTH}px e sem rolagem horizontal`, !screen.text.includes(SAMPLE_LABEL) && screen.width <= COLUMN_WIDTH && screen.scrollWidth <= screen.innerWidth, { width: screen.width, scrollWidth: screen.scrollWidth, innerWidth: screen.innerWidth })
  return screen
}

async function walkViewport(viewport) {
  const tag = `${viewport.width}x${viewport.height}`
  await send('Emulation.setDeviceMetricsOverride', { ...viewport, deviceScaleFactor: 1, mobile: false })
  await openOnboarding()
  const welcome = await checkStep(STEPS[0], tag)
  check(`${tag}: boas-vindas diz "dois passos", cita nome e foto, e não diz "cinco"`, /dois passos/.test(welcome.subtitle ?? '') && /nome/.test(welcome.subtitle ?? '') && /foto/.test(welcome.subtitle ?? '') && !/cinco/i.test(welcome.text), welcome.subtitle)
  await click('Começar')
  await typeName('')
  const empty = await buttonState('Continuar')
  check(`${tag}: nome → título "${STEPS[1].title}" e "Continuar" desabilitado com o campo vazio`, (await h1()) === STEPS[1].title && empty?.disabled === true, { title: await h1(), empty })
  await typeName(NAME)
  await checkStep(STEPS[1], `${tag} (nome válido)`)
  await click('Continuar')
  await checkStep(STEPS[2], tag)
  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  writeFileSync(join(OUT_DIR, `${EVIDENCE_PREFIX}-foto-${tag}.png`), Buffer.from(data, 'base64'))
  await click('Continuar')
  await checkStep(STEPS[3], tag)
  await click(FINISH_LABEL)
  await waitFor(`${NAVIGATION}.page !== 'onboarding'`)
  check(`${tag}: "${FINISH_LABEL}" sai do onboarding`, (await evaluate(`${NAVIGATION}.page`)) !== 'onboarding', await evaluate(`${NAVIGATION}.page`))
}

async function checkInvalidNames() {
  await openOnboarding()
  await click('Começar')
  for (const [text, label] of [['', 'vazio'], ['a', '1 caractere'], ['   ', 'só espaços'], [NAME_21, '21 caracteres']]) {
    await typeName(text)
    await click('Continuar')
    const state = await buttonState('Continuar')
    const title = await h1()
    check(`nome ${label}: "Continuar" desabilitado, o clique não avança e nada é gravado`, state?.disabled === true && title === STEPS[1].title && (await settings()).user_name === undefined, { state, title })
  }
}

async function checkSkip() {
  await typeName('a')
  await click(SKIP_LABEL)
  const title = await h1()
  const stored = await settings()
  check('Pular com nome inválido leva a "Pronto" sem gravar nome nem foto (título sem nome)', title === BARE_DONE_TITLE && stored.user_name === undefined && stored.user_avatar === undefined, { title, stored })
  const screen = await readScreen()
  check('em "Pronto" não há "Pular" e o botão final está habilitado', screen.skip === false && (await buttonState(FINISH_LABEL))?.disabled === false, screen.labels)
  await click(FINISH_LABEL)
  await waitFor(`${NAVIGATION}.page !== 'onboarding'`)
  const after = await settings()
  check('terminar depois de pular não grava perfil: user_name e user_avatar seguem ausentes no banco', after.user_name === undefined && after.user_avatar === undefined, after)
}

async function checkBack() {
  await openOnboarding()
  await click('Começar')
  await typeName(NAME)
  await click('Continuar')
  await click(BACK_LABEL)
  const value = await evaluate(`${NAME_INPUT}.value`)
  check('"Voltar" da foto leva ao nome com "Léo" ainda preenchido e "Continuar" habilitado', (await h1()) === STEPS[1].title && value === NAME && (await buttonState('Continuar'))?.disabled === false, { title: await h1(), value })
  await click('Continuar')
  await click('Continuar')
  const stored = await settings()
  check('o nome vem do perfil salvo: o título de "Pronto" é "Tudo pronto, Léo" e o banco guarda "Léo"', (await h1()) === STEPS[3].title && stored.user_name === NAME, { title: await h1(), stored })
  await click(FINISH_LABEL)
}

async function run() {
  mkdirSync(OUT_DIR, { recursive: true })
  await send('Runtime.enable')
  on('Runtime.exceptionThrown', (params) => runtimeErrors.push(params.exceptionDetails.exception?.description ?? params.exceptionDetails.text))
  await selectBaseProject(evaluate)
  if (await evaluate(`Boolean(${DIALOG})`)) await click('Agora não')
  await checkInvalidNames()
  await checkSkip()
  await checkBack()
  for (const viewport of VIEWPORTS) await walkViewport(viewport)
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
  } finally {
    cdp.close()
  }
}

main().catch((error) => {
  check(`erro de execução na fase ${MODE}`, false, String(error.stack ?? error))
  process.exitCode = 1
})
