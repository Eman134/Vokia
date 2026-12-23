// UP-4: onboarding com nome e foto, diálogo de primeira abertura e linha "Seu perfil". Uso (via perfil-rodar.sh): node e2e/perfil.cdp.mjs <pre|run|post|report> <fase>
// App Tauri real (banco novo e CLI falso). Nada de mock do front nem do banco; as entradas passam pelo mouse e pelo teclado do CDP.
import { mkdirSync, writeFileSync } from 'node:fs'
import { DatabaseSync } from 'node:sqlite'
import { join } from 'node:path'
import { createCdp, sleep, waitUntil, selectBaseProject } from './cdp-comum.mjs'
import { createKit, sameJson } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-perfil'
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2eperfil'
const RESULT_PATH = process.env.E2E_RESULT || 'e2e/RESULTADO-onboarding.md'

const SETTLE_MS = 400
const TYPE_MS = 120
const UI_TIMEOUT_MS = 8000
const TURN_TIMEOUT_MS = 60000
const RELOAD_TIMEOUT_MS = 20000
const MAX_STEPS = 12
const NAME_MAX = 20
const NAME_20 = 'abcdefghijklmnopqrst'
const NAME_21 = 'abcdefghijklmnopqrstu'
const PICK_LABEL = 'Estrela'
const PICK_AVATAR = { icone: 'estrela' }
const NAME = 'Léo'
const NEW_NAME = 'Ana'
const STEP_TITLES = ['Boas-vindas à Vokia', 'Como devemos te chamar?', 'Escolha sua foto']
const SAMPLE_LABEL = 'dados de exemplo'
const NUMBER_WORDS = { dois: 2, três: 3, quatro: 4, cinco: 5, seis: 6, sete: 7, oito: 8, nove: 9, dez: 10 }
const VIEWPORTS = [{ width: 1280, height: 800 }, { width: 1024, height: 700 }]
const LEGACY = {
  'legado-texto': { avatar: 'isso não é json', label: 'user_avatar que não é JSON' },
  'legado-forma': { avatar: JSON.stringify({ icone: 'inexistente' }), label: 'user_avatar com ícone que não existe' },
}
const LEGACY_NAME = 'Beto'
const EVIDENCE_NAME = 'perfil-final.png'

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: RESULT_PATH,
  title: 'Onboarding com nome e foto (UP-4)',
  scriptName: 'perfil.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/perfil-rodar.sh',
})
const { check, resetDataDir } = kit

const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { send, evaluate, invoke, clickElement, waitForAppMount } = cdp
const TEAM = STORE('team')
const PROJECTS = STORE('projects')
const NAVIGATION = STORE('navigation')
const RAIL = STORE('rail')
const DRAFT = STORE('profileDraft')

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

async function typeName(text) {
  await evaluate(`(() => { const input = ${NAME_INPUT}; input.focus(); input.select() })()`)
  if (text === '') {
    for (const type of ['keyDown', 'keyUp']) await send('Input.dispatchKeyEvent', { type, key: 'Backspace', code: 'Backspace', windowsVirtualKeyCode: 8 })
  } else {
    await send('Input.insertText', { text })
  }
  await sleep(TYPE_MS)
}

const counter = () => evaluate(`${NAME_INPUT}.parentElement.querySelector('span').textContent.trim()`)
const invalidFlag = () => evaluate(`${NAME_INPUT}.getAttribute('aria-invalid')`)

const PICKER_SIGNATURE_JS = (root) => `(() => {
  const group = ${root}?.querySelector('[role="group"][aria-label="Sua foto"]')
  if (!group) return null
  return group.outerHTML.replace(/aria-pressed="(true|false)"/g, '').replace(/ icon-selected bg-accent-soft| bg-transparent/g, '')
})()`
const FIELD_SIGNATURE_JS = (root) => `(() => {
  const input = ${root}?.querySelector('input[aria-label="Seu nome"]')
  return input ? { placeholder: input.placeholder, className: input.className, type: input.type } : null
})()`
const pressedLabels = (root) => evaluate(`[...(${root}?.querySelectorAll('[role="group"][aria-label="Sua foto"] button[aria-pressed="true"]') ?? [])].map((button) => button.getAttribute('aria-label'))`)

// Rail: o avatar do usuário é o último filho do pé; expandido, mostra o nome.
const RAIL_PROFILE_JS = `(() => {
  const foot = document.querySelector('button[aria-label="Configurações"]').parentElement
  const wrap = foot.lastElementChild
  const avatar = wrap.querySelector('span.rounded-full[title]')
  return { name: wrap.querySelector('b')?.textContent.trim() ?? null, title: avatar?.getAttribute('title') ?? null, hasArt: Boolean(avatar?.querySelector('svg g')), letter: avatar?.querySelector('svg') ? null : avatar?.textContent.trim() ?? null }
})()`
async function railProfile() {
  await evaluate(`${RAIL}.expanded = true`)
  await sleep(SETTLE_MS)
  const profile = await evaluate(RAIL_PROFILE_JS)
  await evaluate(`${RAIL}.expanded = false`)
  await sleep(SETTLE_MS)
  return profile
}

async function dismissDialog() {
  if (await evaluate(`Boolean(${DIALOG})`)) await click('Agora não')
}

async function reloadApp() {
  await evaluate('location.reload()')
  await sleep(SETTLE_MS * 4)
  await waitForAppMount()
  await waitFor(`${PROJECTS}.projects.some((project) => project.selected)`, RELOAD_TIMEOUT_MS)
  await sleep(SETTLE_MS * 2)
}

async function typedStates(cases, buttonText, tag) {
  for (const [text, expectedEnabled, expectedCounter, label] of cases) {
    await typeName(text)
    const state = await buttonState(buttonText)
    const shown = await counter()
    check(`${tag}: ${label} → "${buttonText}" ${expectedEnabled ? 'habilita' : 'fica desabilitado'}, contador "${expectedCounter}"`, state !== null && state.disabled === !expectedEnabled && shown === expectedCounter, { typed: text, state, counter: shown })
  }
}

const NAME_CASES = [
  ['', false, `0/${NAME_MAX}`, 'vazio'],
  ['a', false, `1/${NAME_MAX}`, '1 caractere'],
  ['   ', false, `0/${NAME_MAX}`, 'só espaços'],
  ['  a  ', false, `1/${NAME_MAX}`, '1 caractere com espaços nas pontas (conta sem as pontas)'],
  [NAME_21, false, `21/${NAME_MAX}`, '21 caracteres'],
  ['Ze', true, `2/${NAME_MAX}`, '2 caracteres'],
  [NAME_20, true, `20/${NAME_MAX}`, '20 caracteres'],
  ['Léo', true, `3/${NAME_MAX}`, '"Léo" com acento conta 3'],
  ['😀😀', true, `2/${NAME_MAX}`, 'dois emojis contam 2'],
  ['  Léo  ', true, `3/${NAME_MAX}`, '"Léo" com espaços nas pontas conta 3'],
]

async function checkDialog() {
  await waitFor(`Boolean(${DIALOG})`)
  const open = await evaluate(`Boolean(${DIALOG})`)
  const stored = await settings()
  check('(e) banco novo, sem user_name: o diálogo de primeira abertura aparece', open && stored.user_name === undefined, { open, user_name: stored.user_name })
  const dialogField = await evaluate(FIELD_SIGNATURE_JS(DIALOG))
  const dialogPicker = await evaluate(PICKER_SIGNATURE_JS(DIALOG))
  check('diálogo: o formulário tem campo "Seu nome" e a grade "Sua foto" com 8 fotos', dialogField !== null && (await evaluate(`${DIALOG}.querySelectorAll('[role="group"] button').length`)) === 8, dialogField)
  await typedStates(NAME_CASES, 'Salvar', 'diálogo')
  await click('Agora não')
  const closed = !(await evaluate(`Boolean(${DIALOG})`))
  await evaluate(`${NAVIGATION}.goTo('backlog')`)
  await sleep(SETTLE_MS)
  await evaluate(`${NAVIGATION}.openConversation()`)
  await sleep(SETTLE_MS)
  check('"Agora não" fecha o diálogo e ele não volta ao navegar por outras páginas', closed && !(await evaluate(`Boolean(${DIALOG})`)), { closed })
  await reloadApp()
  await evaluate(`${NAVIGATION}.openConversation()`)
  await sleep(SETTLE_MS)
  check('"Agora não" só adia: na próxima abertura do app o diálogo volta (nada foi gravado)', (await evaluate(`Boolean(${DIALOG})`)) && (await settings()).user_name === undefined, await settings())
  await evaluate(`${NAME_INPUT}.focus()`)
  await typeName(NAME)
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
  await sleep(SETTLE_MS)
  check('Esc no diálogo (com nome digitado) fecha sem gravar nada, como "Agora não"', !(await evaluate(`Boolean(${DIALOG})`)) && (await settings()).user_name === undefined, await settings())
  return { dialogField, dialogPicker }
}

async function checkBackendRejects() {
  const bad = [['vazio', ''], ['1 caractere', 'a'], ['21 caracteres', NAME_21], ['quebra de linha', 'Ana\nLu'], ['retorno de carro', 'Ana\rLu'], ['só espaços', '   '], ['1 caractere entre espaços', ' a ']]
  const rows = []
  for (const [label, value] of bad) rows.push([label, (await invoke('set_setting', { key: 'user_name', value })).err !== undefined])
  check('banco: user_name recusa vazio, 1, 21, quebra de linha, retorno de carro, só espaços e " a "', rows.every(([, rejected]) => rejected), rows)
  const notJson = await invoke('set_setting', { key: 'user_avatar', value: 'isso não é json' })
  check('banco: user_avatar que não é JSON é recusado na gravação', notJson.err !== undefined, notJson)
  check('banco: nada recusado foi gravado (user_name e user_avatar seguem como antes)', (await settings()).user_name === undefined, await settings())
}

async function checkBackendAccepts() {
  const good = [['Léo (3 caracteres)', NAME], ['2 caracteres', 'Ze'], ['20 caracteres', NAME_20], ['2 emojis', '😀😀']]
  const rows = []
  for (const [label, value] of good) {
    const result = await invoke('set_setting', { key: 'user_name', value })
    rows.push([label, result.err === undefined && (await settings()).user_name === value])
  }
  check('banco: user_name aceita 2, 20, "Léo" (3) e dois emojis, e devolve o mesmo valor', rows.every(([, accepted]) => accepted), rows)
}

async function layoutOfNameStep(tag) {
  const boxes = await evaluate(`(() => {
    const box = (el) => { const r = el.getBoundingClientRect(); return { left: r.left, right: r.right, top: r.top, bottom: r.bottom, width: r.width, height: r.height } }
    const main = document.querySelector('main')
    const mascot = main.querySelector('svg')
    const input = ${NAME_INPUT}
    const counter = input.parentElement.querySelector('span')
    return { heading: box(main.querySelector('h1')), mascot: box(mascot), input: box(input), counter: box(counter), footer: box(main.querySelector('footer')), inner: { width: innerWidth, height: innerHeight }, scrollWidth: document.documentElement.scrollWidth }
  })()`)
  const disjoint = boxes.mascot.bottom <= boxes.input.top && boxes.heading.bottom <= boxes.mascot.top
  const centered = Math.abs((boxes.mascot.left + boxes.mascot.right) / 2 - (boxes.input.left + boxes.input.right) / 2) <= 1
  check(`${tag}: o mascote fica entre o título e o campo, sem sobrepor (mascote.bottom ≤ campo.top) e centralizado sobre ele`, disjoint && centered, boxes)
  check(`${tag}: campo, contador e rodapé dentro da janela e sem rolagem horizontal`, boxes.input.left >= 0 && boxes.input.right <= boxes.inner.width && boxes.counter.bottom <= boxes.footer.top && boxes.scrollWidth <= boxes.inner.width, boxes)
}

async function walkOnboarding() {
  await evaluate(`${NAVIGATION}.goTo('onboarding')`)
  await waitFor(`document.querySelector('h1')?.textContent.trim() === ${JSON.stringify(STEP_TITLES[0])}`)
  const titles = [await h1()]
  const claimed = await evaluate(`document.querySelector('main p')?.textContent ?? ''`)
  const claimedCount = NUMBER_WORDS[/(?:São|são) (\p{L}+) passos/u.exec(claimed)?.[1]] ?? null
  const startState = await buttonState('Começar')
  await click('Começar')
  titles.push(await h1())
  const nameStepSample = await evaluate(`document.querySelector('main').innerText.includes(${JSON.stringify(SAMPLE_LABEL)})`)

  for (const viewport of VIEWPORTS) {
    await send('Emulation.setDeviceMetricsOverride', { ...viewport, deviceScaleFactor: 1, mobile: false })
    await sleep(SETTLE_MS)
    await layoutOfNameStep(`etapa nome ${viewport.width}x${viewport.height}`)
  }
  await send('Emulation.setDeviceMetricsOverride', { ...VIEWPORTS[0], deviceScaleFactor: 1, mobile: false })
  await sleep(SETTLE_MS)

  const onboardingField = await evaluate(FIELD_SIGNATURE_JS('document.querySelector("main")'))
  await typedStates(NAME_CASES, 'Continuar', 'onboarding nome')
  await typeName('')
  await click('Continuar')
  check('onboarding: "Continuar" com o nome vazio não avança (continua em "Como devemos te chamar?")', (await h1()) === STEP_TITLES[1] && (await settings()).user_name === undefined, await h1())
  await typeName(NAME)
  await click('Continuar')
  titles.push(await h1())
  await evaluate(`${DRAFT}.name = 'a'`)
  await sleep(TYPE_MS)
  const invalidOnPhoto = await buttonState('Continuar')
  await evaluate(`${DRAFT}.name = ${JSON.stringify(NAME)}`)
  await sleep(TYPE_MS)
  const validOnPhoto = await buttonState('Continuar')
  check('foto: "Continuar" só fica desabilitado quando o nome do rascunho é inválido (1 caractere) e habilita de novo com "Léo"', invalidOnPhoto?.disabled === true && validOnPhoto?.disabled === false, { invalidOnPhoto, validOnPhoto })
  const afterName = await settings()
  const picker = await evaluate(PICKER_SIGNATURE_JS('document.querySelector("main")'))
  const pressedNone = await pressedLabels('document.querySelector("main")')
  const stepThreeSample = await evaluate(`document.querySelector('main').innerText.includes(${JSON.stringify(SAMPLE_LABEL)})`)
  check('(a) as duas primeiras etapas depois das boas-vindas são nome e foto, nessa ordem', sameJson(titles, STEP_TITLES), titles)
  check('(a) as etapas de nome e foto não têm o marcador "dados de exemplo"', nameStepSample === false && stepThreeSample === false, { nameStepSample, stepThreeSample })
  check('onboarding: avançar da etapa do nome grava user_name "Léo" (3 caracteres) no banco real', afterName.user_name === NAME, afterName)
  check('onboarding: a etapa da foto abre sem nenhuma foto marcada (padrão é a inicial)', pressedNone.length === 0, pressedNone)

  await click('Continuar')
  const stored = await settings()
  check('(d) avançar sem escolher foto grava user_avatar "null" (cai na inicial)', stored.user_avatar === 'null' && stored.user_name === NAME, stored)
  let steps = titles.length + 1
  while ((await buttonState('Abrir o mapa do time')) === null && steps < MAX_STEPS) {
    const hasClaudeOnly = await evaluate(`Boolean(${buttonJs('Continuar só com Claude')})`)
    if ((await buttonState(hasClaudeOnly ? 'Continuar só com Claude' : 'Continuar'))?.disabled !== false) {
      await click('Pular e ir para o fim')
      steps += 1
      break
    }
    await click(hasClaudeOnly ? 'Continuar só com Claude' : 'Continuar')
    steps += 1
  }
  const doneState = await buttonState('Abrir o mapa do time')
  const doneTitle = await h1()
  check('"Começar" (boas-vindas) e "Abrir o mapa do time" (pronto) nunca ficam desabilitados', startState?.disabled === false && doneState?.disabled === false, { startState, doneState })
  check(`pronto: o título usa o nome do perfil salvo ("Tudo pronto, ${NAME}"), não um nome fixo`, doneTitle === `Tudo pronto, ${NAME}`, doneTitle)
  check('onboarding: o fluxo termina em "Pronto" (botão "Abrir o mapa do time")', (await buttonState('Abrir o mapa do time')) !== null, await h1())
  const total = steps
  const expected = [total - 2, total - 1]
  check(`texto de boas-vindas: o número de passos que ele anuncia (${claimedCount ?? 'nenhum'}) bate com as etapas depois das boas-vindas (${total} telas; ${total - 2} sem o "Pronto", ${total - 1} com ele)`, claimedCount !== null && expected.includes(claimedCount), { claimed, claimedCount, total, titles })
  return { onboardingField, picker }
}

async function checkRailAfterOnboarding() {
  await click('Abrir o mapa do time')
  await waitFor(`Boolean(document.querySelector('button[aria-label="Configurações"]'))`)
  const rail = await railProfile()
  check('(d) sem foto, o trilho mostra a inicial "L" do nome (nenhum desenho) e o nome "Léo"', rail.name === NAME && rail.hasArt === false && rail.letter === 'L', rail)
}

async function pickPhotoInOnboarding() {
  await evaluate(`${NAVIGATION}.goTo('onboarding')`)
  await waitFor(`document.querySelector('h1')?.textContent.trim() === ${JSON.stringify(STEP_TITLES[0])}`)
  await click('Começar')
  const prefilled = await evaluate(`${NAME_INPUT}.value`)
  await click('Continuar')
  const photoTitle = await h1()
  if (photoTitle !== STEP_TITLES[2]) throw new Error(`depois de reabrir, "Continuar" levou a "${photoTitle}" em vez da etapa da foto (nome preenchido: "${prefilled}")`)
  await clickElement(`document.querySelector('button[aria-label="${PICK_LABEL}"]')`)
  const pressed = await pressedLabels('document.querySelector("main")')
  await click('Continuar')
  const stored = await settings()
  check('onboarding: reabrir mostra o nome salvo já preenchido ("Léo")', prefilled === NAME, prefilled)
  check('(c) escolher a foto "Estrela" marca só ela (aria-pressed) e avançar grava user_avatar {"icone":"estrela"}', sameJson(pressed, [PICK_LABEL]) && sameJson(JSON.parse(stored.user_avatar ?? 'null'), PICK_AVATAR), { pressed, stored })
  if ((await buttonState('Abrir o mapa do time')) === null) await click('Pular e ir para o fim')
  await click('Abrir o mapa do time')
  await waitFor(`Boolean(document.querySelector('button[aria-label="Configurações"]'))`)
}

async function checkUserEverywhere(tag) {
  const rail = await railProfile()
  check(`(c) ${tag}: o trilho mostra o nome "Léo" e o desenho da foto escolhida`, rail.name === NAME && rail.hasArt === true, rail)
  await evaluate(`${NAVIGATION}.openConversation()`)
  await sleep(SETTLE_MS)
}

async function checkUserMessage() {
  const args = JSON.stringify({ text: 'oi', to: 'ember', projectId: await evaluate(`${PROJECTS}.selected.id`) })
  await evaluate(`void window.__TAURI_INTERNALS__.invoke('send_request', ${args})`)
  await waitFor(`Object.values(${TEAM}.states).some((state) => state !== 'idle')`)
  await waitFor(`Object.values(${TEAM}.states).every((state) => state === 'idle')`, TURN_TIMEOUT_MS)
  await sleep(SETTLE_MS)
  const message = await evaluate(`(() => {
    const spans = [...document.querySelectorAll('section span.rounded-full[title="${NAME}"]')]
    return { count: spans.length, hasArt: spans.length > 0 && spans.every((span) => Boolean(span.querySelector('svg g'))) }
  })()`)
  check('(c) a mensagem do usuário na conversa mostra o avatar escolhido, com o nome "Léo" (title)', message.count > 0 && message.hasArt, message)
}

async function checkSettingsRow(reference) {
  await evaluate(`${NAVIGATION}.goTo('config')`)
  await waitFor(`Boolean(document.querySelector('[data-testid="profile-row"]'))`)
  const row = await evaluate(`(() => { const section = document.querySelector('[data-testid="profile-row"]'); return { label: section.getAttribute('aria-label'), text: section.innerText.replace(/\\s+/g, ' ').trim(), hasArt: Boolean(section.querySelector('span.rounded-full svg g')) } })()`)
  check('Configurações: a linha "Seu perfil" mostra o nome "Léo" e a foto escolhida, com o botão Editar', row.label === 'Seu perfil' && row.text.includes(NAME) && row.text.includes('Editar') && row.hasArt, row)
  await click('Editar')
  const rowRoot = `document.querySelector('[data-testid="profile-row"]')`
  const field = await evaluate(FIELD_SIGNATURE_JS(rowRoot))
  const picker = await evaluate(PICKER_SIGNATURE_JS(rowRoot))
  check('mesmo formulário: o campo do nome é idêntico no diálogo, no onboarding e em Configurações (placeholder, classes, tipo)', field !== null && sameJson(field, reference.dialogField) && sameJson(field, reference.onboardingField), { field, dialog: reference.dialogField, onboarding: reference.onboardingField })
  check('mesmo formulário: a grade de fotos é idêntica no diálogo, no onboarding e em Configurações (8 botões, rótulos, classes)', picker !== null && picker === reference.dialogPicker && picker === reference.picker, { settings: picker?.length, dialog: reference.dialogPicker?.length, onboarding: reference.picker?.length })
  check('Configurações: ao editar, a foto salva vem marcada e o nome vem preenchido', sameJson(await pressedLabels(rowRoot), [PICK_LABEL]) && (await evaluate(`${NAME_INPUT}.value`)) === NAME, await pressedLabels(rowRoot))
  await typeName('a')
  check('Configurações: nome de 1 caractere deixa "Salvar" desabilitado', (await buttonState('Salvar'))?.disabled === true, await buttonState('Salvar'))
  await clickElement(`document.querySelector('button[aria-label="${PICK_LABEL}"]')`)
  await typeName(NEW_NAME)
  await click('Salvar')
  const stored = await settings()
  const rail = await railProfile()
  check('Configurações: tirar a foto e trocar o nome para "Ana" grava user_name e user_avatar "null"', stored.user_name === NEW_NAME && stored.user_avatar === 'null', stored)
  check('Configurações: o trilho passa a mostrar "Ana" com a inicial "A" (sem desenho), sem recarregar', rail.name === NEW_NAME && rail.hasArt === false && rail.letter === 'A', rail)
}

async function runMain() {
  await selectBaseProject(evaluate)
  const reference = await checkDialog()
  await checkBackendRejects()
  const walked = await walkOnboarding()
  await checkRailAfterOnboarding()
  await pickPhotoInOnboarding()
  await checkUserEverywhere('depois do onboarding')
  await checkUserMessage()
  await reloadApp()
  await evaluate(`${NAVIGATION}.openConversation()`)
  await sleep(SETTLE_MS)
  check('recarregar: com user_name salvo o diálogo de primeira abertura não aparece', !(await evaluate(`Boolean(${DIALOG})`)), {})
  await checkUserEverywhere('depois de recarregar (a foto escolhida ficou salva)')
  await checkSettingsRow({ ...reference, ...walked })
  await checkBackendAccepts()
  await invoke('set_setting', { key: 'user_name', value: NEW_NAME })
  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  mkdirSync(OUT_DIR, { recursive: true })
  writeFileSync(join(OUT_DIR, EVIDENCE_NAME), Buffer.from(data, 'base64'))
}

async function runLegacy() {
  const legacy = LEGACY[PHASE]
  await selectBaseProject(evaluate)
  await sleep(SETTLE_MS)
  const dialog = await evaluate(`Boolean(${DIALOG})`)
  const rail = await railProfile()
  check(`${legacy.label}: o app abre normalmente com o nome gravado e sem diálogo de primeira abertura`, dialog === false && rail.name === LEGACY_NAME, { dialog, rail })
  check(`${legacy.label}: o trilho cai na inicial "B" (sem desenho) e não quebra a tela`, rail.hasArt === false && rail.letter === 'B', rail)
  await evaluate(`${NAVIGATION}.goTo('config')`)
  await waitFor(`Boolean(document.querySelector('[data-testid="profile-row"]'))`)
  const row = await evaluate(`document.querySelector('[data-testid="profile-row"]').innerText.replace(/\\s+/g, ' ')`)
  await click('Editar')
  const pressed = await pressedLabels(`document.querySelector('[data-testid="profile-row"]')`)
  check(`${legacy.label}: Configurações abre com o nome "${LEGACY_NAME}", edita sem foto marcada e o formulário continua inteiro`, row.includes(LEGACY_NAME) && pressed.length === 0 && (await evaluate(`${NAME_INPUT}.value`)) === LEGACY_NAME && (await evaluate(`document.querySelectorAll('[role="group"][aria-label="Sua foto"] button').length`)) === 8, { row, pressed })
  await click('Cancelar')
  await evaluate(`${NAVIGATION}.openConversation()`)
  await sleep(SETTLE_MS)
  await evaluate(`document.querySelector('form')?.dispatchEvent(new PointerEvent('pointerenter'))`)
  check(`${legacy.label}: a conversa carrega e a barra de pedido continua disponível`, await waitFor(`Boolean(document.querySelector('form input[role="combobox"]'))`), {})
}

function prepareLegacyDb() {
  const db = new DatabaseSync(kit.dbPath)
  try {
    const put = db.prepare('INSERT OR REPLACE INTO settings (key, value) VALUES (?, ?)')
    put.run('user_name', LEGACY_NAME)
    put.run('user_avatar', LEGACY[PHASE].avatar)
  } finally {
    db.close()
  }
}

function verifyDatabase() {
  if (PHASE !== 'perfil') return
  const rows = Object.fromEntries(kit.readDb(`SELECT key, value FROM settings WHERE key IN ('user_name', 'user_avatar')`).map((row) => [row.key, row.value]))
  check('banco: ao fim, user_name guarda "Ana" (sem espaços) e user_avatar guarda "null"', rows.user_name === NEW_NAME && rows.user_avatar === 'null', rows)
}

async function main() {
  if (MODE === 'report') return kit.report()
  if (MODE === 'restore') return
  if (MODE === 'pre') return PHASE === 'perfil' ? resetDataDir() : prepareLegacyDb()
  if (MODE === 'post') return verifyDatabase()
  await cdp.connect()
  try {
    await waitForAppMount()
    await sleep(SETTLE_MS * 2)
    if (PHASE === 'perfil') await runMain()
    else await runLegacy()
  } finally {
    cdp.close()
  }
}

main().catch((error) => {
  check(`erro de execução na fase ${PHASE}`, false, String(error.stack ?? error))
  process.exitCode = 1
})
