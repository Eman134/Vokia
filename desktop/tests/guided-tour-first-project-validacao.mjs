// Garante que o tour do primeiro projeto:
// 1. visita Tasks, Agentes e Artefatos, nesta ordem, com contagem, Voltar e Concluir corretos;
// 2. não reaparece nos projetos seguintes, nem depois de reabrir o app;
// 3. tem os textos das três páginas em pt-BR e en-US.
// E que o segundo projeto mostra, uma única vez, onde trocar de projeto.
// Execução: cd desktop && node --import ./tests/setup-locale.mjs --test tests/guided-tour-first-project-validacao.mjs
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { beforeEach, test } from 'node:test'
import { createJiti } from 'jiti'

const VISITED_PAGES = ['backlog', 'agentes', 'canvas']
const TOUR_SETTING = 'guided_tour_state'
let settings = {}

globalThis.window = globalThis
globalThis.__TAURI_INTERNALS__ = {
  invoke: async (command, args) => {
    if (command === 'get_settings') return { ...settings }
    if (args?.key !== undefined) settings[args.key] = args.value
    return null
  },
  transformCallback: () => 0,
  unregisterCallback: () => {},
}

const jiti = createJiti(import.meta.url)
const { nextTick, ref } = jiti('vue')
const { createPinia, defineStore, setActivePinia } = jiti('pinia')
const { useGuidedTour } = jiti('../src/features/onboarding/useGuidedTour.ts')
const { useNavigation } = jiti('../src/shell/useNavigation.ts')
const { useProjects } = jiti('../src/features/projects/useProjects.ts')

// Cada chamada é uma abertura do app: stores novas, com as configurações já gravadas.
async function openApp() {
  setActivePinia(createPinia())
  // A navegação só consulta estes dois; os reais iniciariam terminais e leitura de arquivos.
  defineStore('ptyTerminals', () => ({ workspaceOpen: ref(false) }))()
  defineStore('workspaceTree', () => ({ isEditorPageActive: ref(false) }))()
  const app = { tour: useGuidedTour(), navigation: useNavigation(), projects: useProjects() }
  app.navigation.page = 'novo-projeto'
  await app.tour.start()
  return app
}

// O que useNovoProjeto faz ao concluir a criação: seleciona, entra no projeto e avisa o tour.
async function createProject({ tour, navigation, projects }, id) {
  projects.projects = [...projects.projects.map((project) => ({ ...project, selected: false })), { id, name: `Projeto ${id}`, selected: true }]
  projects.loaded = true
  navigation.openHome()
  await nextTick()
  tour.onFirstProjectCreated()
  await nextTick()
}

async function press(tour, action) {
  tour[action]()
  await nextTick()
}

const savedTour = () => JSON.parse(settings[TOUR_SETTING])

beforeEach(() => {
  settings = {}
})

test('o primeiro projeto leva do pedido às Tasks, aos Agentes e aos Artefatos', async () => {
  const app = await openApp()
  const { tour, navigation } = app
  await createProject(app, 1)

  assert.equal(tour.currentStep?.id, 'pedido')
  assert.equal(navigation.conversationOpen, true)
  assert.equal(tour.totalSteps, 5)
  assert.equal(tour.currentStepNumber, 2)

  for (const [index, page] of VISITED_PAGES.entries()) {
    await press(tour, 'nextStep')
    assert.equal(tour.currentStep?.id, page)
    assert.equal(navigation.page, page)
    assert.equal(tour.currentStepNumber, index + 3)
    assert.equal(tour.isLastStep, page === 'canvas')
  }

  await press(tour, 'nextStep')
  assert.equal(tour.currentStep, null)
  assert.equal(savedTour().tourCompleted, true)
  assert.deepEqual(savedTour().seenPages, ['pedido', ...VISITED_PAGES])
})

test('Voltar percorre as páginas no sentido inverso até a conversa', async () => {
  const app = await openApp()
  const { tour, navigation } = app
  await createProject(app, 1)
  for (const _page of VISITED_PAGES) await press(tour, 'nextStep')

  for (const page of ['agentes', 'backlog']) {
    await press(tour, 'prevStep')
    assert.equal(tour.currentStep?.id, page)
    assert.equal(navigation.page, page)
  }
  await press(tour, 'prevStep')
  assert.equal(tour.currentStep?.id, 'pedido')
  assert.equal(navigation.conversationOpen, true)
})

test('abrir a próxima página por conta própria avança o tour', async () => {
  const app = await openApp()
  const { tour, navigation } = app
  await createProject(app, 1)
  await press(tour, 'nextStep')

  navigation.goTo('agentes')
  await nextTick()
  assert.equal(tour.currentStep?.id, 'agentes')
  assert.equal(tour.currentStepNumber, 4)
})

test('depois de concluído, o tour não reaparece em outro projeto nem ao reabrir o app', async () => {
  const first = await openApp()
  await createProject(first, 1)
  for (let step = 0; step <= VISITED_PAGES.length; step += 1) await press(first.tour, 'nextStep')
  await createProject(first, 2)
  assert.equal(first.tour.isGuidedSequence, false)
  assert.equal(first.tour.currentStep, null)

  const reopened = await openApp()
  await createProject(reopened, 3)
  for (const page of VISITED_PAGES) {
    reopened.navigation.goTo(page)
    await nextTick()
    assert.equal(reopened.tour.currentStep, null)
  }
})

test('fechar o app no meio do tour não o reinicia no projeto seguinte', async () => {
  const first = await openApp()
  await createProject(first, 1)
  await press(first.tour, 'nextStep')
  assert.equal(savedTour().firstProjectDone, true)

  const reopened = await openApp()
  await createProject(reopened, 2)
  assert.equal(reopened.tour.isGuidedSequence, false)
})

test('o segundo projeto aponta os dois seletores uma única vez', async () => {
  const app = await openApp()
  const { tour, navigation } = app
  await createProject(app, 1)
  for (let step = 0; step <= VISITED_PAGES.length; step += 1) await press(tour, 'nextStep')

  tour.onSecondProjectCreated()
  assert.equal(tour.currentStep?.id, 'trocar-projeto-direita')
  assert.equal(tour.totalSteps, 2)
  navigation.goTo('backlog')
  await nextTick()
  assert.equal(tour.currentStep?.id, 'trocar-projeto-direita')
  await press(tour, 'nextStep')
  assert.equal(tour.currentStep?.id, 'trocar-projeto-esquerda')
  await press(tour, 'prevStep')
  assert.equal(tour.currentStep?.id, 'trocar-projeto-direita')
  await press(tour, 'nextStep')
  await press(tour, 'nextStep')
  assert.equal(tour.currentStep, null)

  const reopened = await openApp()
  reopened.tour.onSecondProjectCreated()
  assert.equal(reopened.tour.currentStep, null)
})

test('quem pulou o onboarding não vê a dica do segundo projeto', async () => {
  const app = await openApp()
  app.tour.skipAll()
  app.tour.onSecondProjectCreated()
  assert.equal(app.tour.currentStep, null)
})

test('as três páginas têm todos os textos em pt-BR e en-US', () => {
  for (const locale of ['pt-BR', 'en-US']) {
    const { onboarding } = JSON.parse(readFileSync(new URL(`../src/i18n/locales/${locale}/agents.json`, import.meta.url), 'utf8'))
    for (const page of [...VISITED_PAGES, 'trocar-projeto-direita', 'trocar-projeto-esquerda']) {
      for (const field of ['title', 'description', 'firstActionHint']) {
        assert.ok(onboarding.tour.steps[page]?.[field]?.trim(), `${locale}: ${page}.${field}`)
      }
    }
  }
})
