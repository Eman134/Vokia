// E2E da seleção de projeto. Uso (via selecao-projeto-rodar.sh): node e2e/selecao-projeto.cdp.mjs
// App Tauri real e banco isolado; os projetos nascem pelo mesmo fluxo da tela de novo projeto.
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { waitUntil } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'
import { STORE } from './store-acessor.mjs'

const SETTLE_MS = 700
const WAIT_MS = 20000
const MAX_TOUR_STEPS = 8
const FIRST = 'Alfa'
const SECOND = 'Beta'
const PAGES = ['backlog', 'agentes', 'canvas']

const run = createVisualRun({
  outDir: process.env.OUT_DIR,
  resultPath: 'e2e/RESULTADO-selecao-projeto.md',
  title: 'Seleção de projeto e dica de troca no segundo projeto',
  scriptName: 'selecao-projeto.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/selecao-projeto-rodar.sh',
})
const { cdp, check, viewport, screenshot, sleep } = run
const { evaluate, send, clickElement } = cdp
const folders = []

const TESTID = (id) => `document.querySelector('[data-testid="${id}"]')`
const until = (js) => waitUntil(() => evaluate(`Boolean(${js})`), WAIT_MS)
const tourStep = () => evaluate(`${TESTID('guided-tour-card')}?.dataset.step ?? null`)
const pickerLabel = () => evaluate(`${TESTID('project-pages-picker')}?.getAttribute('aria-label') ?? null`)
const switcherText = () => evaluate(`${TESTID('rail-project-switcher')}?.innerText.trim() ?? null`)
const page = () => evaluate(`${STORE('navigation')}.page`)

async function click(js) {
  await clickElement(js)
  await sleep(SETTLE_MS)
}

async function createProject(name) {
  const folder = mkdtempSync(join(tmpdir(), 'vokia-e2e-selecao-'))
  folders.push(folder)
  // A store do formulário só existe depois que a tela de novo projeto monta.
  await evaluate(`${STORE('navigation')}.goTo('novo-projeto')`)
  if (!(await until(STORE('newProject')))) throw new Error('a tela de novo projeto não abriu')
  const error = await evaluate(`(async () => {
    const wizard = ${STORE('newProject')}
    wizard.originKind = 'folder'
    wizard.path = ${JSON.stringify(folder)}
    wizard.name = ${JSON.stringify(name)}
    await wizard.create()
    return wizard.error?.message ?? null
  })()`)
  if (error !== null) throw new Error(`criar ${name} falhou: ${error}`)
  await sleep(SETTLE_MS)
}

// O destaque tem de envolver o elemento apontado, não só existir.
const highlightCovers = (id) =>
  evaluate(`(() => {
    const mark = ${TESTID('guided-tour-highlight')}?.getBoundingClientRect()
    const target = ${TESTID(id)}?.getBoundingClientRect()
    return Boolean(mark && target && target.width > 0 && mark.left <= target.left && mark.top <= target.top && mark.right >= target.right && mark.bottom >= target.bottom)
  })()`)

async function finishFirstTour() {
  for (let step = 0; step < MAX_TOUR_STEPS && (await tourStep()) !== null; step += 1) await click(TESTID('guided-tour-next'))
}

async function checkDoubleClick(label) {
  for (const target of PAGES) {
    const before = await pickerLabel()
    await click(TESTID(`project-page-${target}`))
    const opened = await page()
    await click(TESTID(`project-page-${target}`))
    const after = await pickerLabel()
    check(`${label}: clicar duas vezes em ${target} mantém o projeto`, opened === target && (await page()) === 'work-hub' && after === before, { before, opened, after })
  }
}

async function checkSingleProject() {
  await createProject(FIRST)
  await finishFirstTour()
  check('o tour do primeiro projeto termina', (await tourStep()) === null)
  // Sem perfil salvo, recarregar o app volta para as boas-vindas.
  await evaluate(`${STORE('userProfile')}.save('Kai', { icone: 'sol' })`)
  await evaluate(`${STORE('sidebarScope')}.showAllProjects()`)
  await sleep(SETTLE_MS)
  await evaluate('location.reload()')
  await cdp.waitForAppMount()
  await until(`${STORE('projects')}.projects.length === 1 && ${TESTID('rail-project-switcher')}`)
  await sleep(SETTLE_MS)
  check('com um só projeto, ele vem selecionado ao abrir o app', (await switcherText())?.includes(FIRST) && (await pickerLabel()) === FIRST, { switcher: await switcherText(), picker: await pickerLabel() })
  await screenshot('projeto-unico')
  await checkDoubleClick('um projeto')
}

async function checkSecondProject() {
  await createProject(SECOND)
  await until(TESTID('guided-tour-highlight'))
  check('criar o segundo projeto aponta o seletor da direita', (await tourStep()) === 'trocar-projeto-direita' && (await highlightCovers('project-pages-picker')) && (await pickerLabel()) === SECOND, { step: await tourStep(), picker: await pickerLabel() })
  await screenshot('dica-direita')
  await click(TESTID('guided-tour-next'))
  check('a segunda dica aponta o seletor superior esquerdo', (await tourStep()) === 'trocar-projeto-esquerda' && (await highlightCovers('rail-project-switcher')) && (await switcherText())?.includes(SECOND), { step: await tourStep(), switcher: await switcherText() })
  await screenshot('dica-esquerda')
  await click(TESTID('guided-tour-next'))
  check('concluir fecha a dica', (await tourStep()) === null)
}

async function checkTwoProjects() {
  await evaluate(`${STORE('sidebarScope')}.showAllProjects()`)
  await sleep(SETTLE_MS)
  await click(TESTID('project-pages-picker'))
  await click(`[...document.querySelectorAll('[data-testid="project-pages-picker-menu"] [role=menuitem]')].find((row) => row.textContent.includes('${FIRST}'))`)
  check('em todos os projetos, o seletor da direita guarda a escolha', (await pickerLabel()) === FIRST)
  await checkDoubleClick('todos os projetos')
  await evaluate(`${STORE('sidebarScope')}.showProject(${STORE('projects')}.selected.id)`)
  await sleep(SETTLE_MS)
  await checkDoubleClick('um projeto escolhido')
  await screenshot('dois-projetos')
}

await cdp.connect()
await send('Emulation.setFocusEmulationEnabled', { enabled: true })
await cdp.waitForAppMount()
await viewport(1440, 900)
for (const scenario of [checkSingleProject, checkSecondProject, checkTwoProjects]) {
  try {
    // O aviso de atualização dos CLIs chega a qualquer momento e cobriria o cartão do tour.
    await evaluate(`${STORE('providers')}.dismissUpdatePopup()`)
    await scenario()
  } catch (error) {
    check(`${scenario.name} terminou sem exceção`, false, String(error))
    await screenshot(`falha-${scenario.name}`)
  }
}
const exitCode = run.report()
cdp.close()
for (const folder of folders) rmSync(folder, { recursive: true, force: true })
process.exit(exitCode)
