// E2E da Etapa 50B (time dinâmico no front) no app Tauri real. Uso: bash e2e/time-dinamico-app.sh start && node e2e/time-dinamico.cdp.mjs
// Cobre: time vindo de list_agents, cinco nomes (com acento) em Conversas/menu @/barra, avatar do perfil, mensagens entre agentes sem recolhimento,
// roteamento por menção, id desconhecido, agente sem estado, e Iniciar/leaderName antes e depois do time carregar.
// As "mutações" alteram só o estado em memória do roster (nunca o código) e confirmam que as verificações ficam vermelhas.
import { mkdirSync, writeFileSync } from 'node:fs'
import { createCdp, selectBaseProject, sleep, waitUntil } from './cdp-comum.mjs'
import { createComposer, STORE } from './composer-comum.mjs'
import { TEAM_AGENTS, TEAM_NAMES } from './time-fixture.mjs'

const OUT_DIR = 'e2e/evidencias-50b'
const SETTLE_MS = 400
const SEND_TIMEOUT_MS = 8000
const PLAIN = (expression) => `JSON.parse(JSON.stringify(${expression}))`
const PILL_EL = `document.querySelector('form:has(input[role="combobox"])')`
const RUN_BUTTON_EL = `document.querySelector('[data-testid="run-item"]')`
const AGENT_CARD_SELECTOR = 'aside button[aria-label^="Abrir conversa de "]:not([aria-label="Abrir conversa de todos"])'
const ASIDE_CARD_NAMES_JS = `[...document.querySelectorAll(${JSON.stringify(AGENT_CARD_SELECTOR)})].map((button) => button.textContent.trim().split(/\\s{2,}|\\n/)[0].replace(/(Tech lead|Frontend Developer|Backend Developer|QA Engineer|Researcher|livre|trabalhando).*$/, '').trim())`

const cdp = createCdp({ port: 9222, appUrlPrefix: 'http://localhost:1420' })
const composer = createComposer(cdp)
const { evaluate, invoke, send, clickElement } = cdp
const { focus: focusComposer, clear: clearComposer, type: typeText, menuNames, sentRequests, waitIdle, installRequestLog } = composer
const pressEnter = () => composer.press('Enter')
const results = []

function check(name, passed, detail = '') {
  results.push({ name, passed: Boolean(passed), detail })
  console.log(`${passed ? 'PASSOU' : 'FALHOU'} | ${name}${passed ? '' : ` | ${JSON.stringify(detail)}`}`)
}
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b)
const sortedKeys = (object) => Object.fromEntries(Object.entries(object).sort(([a], [b]) => a.localeCompare(b)))

const asideNames = () => evaluate(ASIDE_CARD_NAMES_JS)
const rosterNames = () => evaluate(PLAIN(`${STORE('roster')}.agents.map((agent) => agent.name)`))
const errorCount = async () => (await composer.errors()).length
const svgOf = (index) => evaluate(`document.querySelectorAll(${JSON.stringify(AGENT_CARD_SELECTOR)})[${index}].querySelector('svg g').innerHTML`)

async function goToConversations() {
  await evaluate(`${STORE('navigation')}.openConversation()`)
  await sleep(SETTLE_MS)
}

async function seedFeed(messages) {
  await evaluate(`(() => { const team = ${STORE('team')}; team.feed.splice(0); for (const [i, m] of ${JSON.stringify(messages)}.entries()) team.feed.push({ type: 'message', ...m, time: Date.now() + i, projectId: null }) })()`)
  await sleep(SETTLE_MS)
}

const detailsCount = () => evaluate(`document.querySelectorAll('details').length`)
const shows = (text) => evaluate(`document.body.innerText.includes(${JSON.stringify(text)})`)

async function sourceAndSurfaces() {
  const listing = await invoke('list_agents')
  check('list_agents real devolve os cinco agentes iniciais iguais à fixture das suítes', same(listing.ok?.agents.map(sortedKeys), TEAM_AGENTS.map(sortedKeys)), listing)
  check('store roster tem os cinco nomes na ordem, com acento', same(await rosterNames(), TEAM_NAMES), await rosterNames())
  check('Conversas (lista lateral) mostra os cinco nomes na ordem', same(await asideNames(), TEAM_NAMES), await asideNames())
  await focusComposer()
  await clearComposer()
  await typeText('@')
  check('menu do @ lista os cinco nomes na ordem', same(await menuNames(), TEAM_NAMES), await menuNames())
  for (const [typed, expected, why] of [
    ['@sentry', ['Sentry'], '"@sentry" (sem acento) filtra para Sentry'],
    ['@té', ['Sentry'], '"@té" (com acento) filtra para Sentry'],
    ['@ti', [], '"@ti" não casa nenhum nome (a nota diz Sentry, mas "ti" não é prefixo de Sentry)'],
    ['@r', ['Oracle'], '"@r" filtra para Oracle'],
  ]) {
    await clearComposer()
    await typeText(typed)
    check(why, same(await menuNames(), expected), await menuNames())
  }
  await clearComposer()
}

async function statesAndAvatars() {
  const dotClasses = await evaluate(`[...document.querySelectorAll(${JSON.stringify(AGENT_CARD_SELECTOR)})].flatMap((button) => [...button.querySelectorAll('span')].map((span) => span.className)).join(' ')`)
  check('nenhuma classe "undefined" nos cartões antes de qualquer evento de estado', !dotClasses.includes('undefined'), dotClasses.slice(0, 200))
  check('stateOf de agente sem evento (Oracle) e de id desconhecido é idle', same(await evaluate(`[${STORE('team')}.stateOf('oracle'), ${STORE('team')}.stateOf('zzz')]`), ['idle', 'idle']))
  await evaluate(`(() => { const team = ${STORE('team')}; team.states.kairo = 'thinking'; team.states.sentry = 'waiting'; team.states.oracle = 'thinking' })()`)
  await sleep(SETTLE_MS)
  const barText = await evaluate(`${PILL_EL}.innerText`)
  const dashes = await evaluate(`${PILL_EL}.querySelectorAll('[data-testid="agent-dash"] > span').length`)
  check('três agentes ativos (Kairo, Sentry, Oracle): barra diz "3 em paralelo" com três traços', barText.includes('3 em paralelo') && dashes === 3, { barText, dashes })
  const cardStatus = await evaluate(`[...document.querySelectorAll(${JSON.stringify(AGENT_CARD_SELECTOR)})].map((button) => button.innerText.replace(/\\s+/g, ' ').trim())`)
  check('cartões: Ember e Vexa livres; Kairo, Sentry e Oracle trabalhando', cardStatus.map((text) => text.includes('livre')).join() === 'true,true,false,false,false', cardStatus)
  await evaluate(`(() => { const team = ${STORE('team')}; for (const id of ['kairo', 'sentry', 'oracle']) team.states[id] = 'idle' })()`)

  const before = [await svgOf(0), await svgOf(2)]
  check('avatares de Ember (quarzo) e Kairo (vesper) diferem', before[0] !== before[1])
  await evaluate(`${STORE('roster')}.agents.find((agent) => agent.id === 'kairo').avatar = 'quarzo'`)
  await sleep(SETTLE_MS)
  const after = await svgOf(2)
  check('trocar o avatar do perfil de Kairo para quarzo redesenha o cartão igual ao da Ember', after === before[0] && after !== before[1])
  await evaluate(`${STORE('roster')}.agents.find((agent) => agent.id === 'kairo').avatar = 'vesper'`)
  await sleep(SETTLE_MS)
  check('voltar o avatar para vesper restaura a arte original', (await svgOf(2)) === before[1])
}

async function groupsRenderIndividually() {
  await seedFeed([
    { from: 'ember', to: 'vexa', text: 'Vexa, olha isto' },
    { from: 'ember', to: 'vexa', text: 'Outro ponto' },
    { from: 'vexa', to: 'ember', text: 'Feito' },
    { from: 'ember', to: 'vexa', text: 'Mais um' },
    { from: 'vexa', to: 'ember', text: 'Ok um' },
    { from: 'ember', to: 'vexa', text: 'Mais dois' },
    { from: 'vexa', to: 'kairo', text: 'Kairo, revise' },
  ])
  const texts = ['Vexa, olha isto', 'Outro ponto', 'Feito', 'Mais um', 'Ok um', 'Mais dois', 'Kairo, revise']
  const visible = await Promise.all(texts.map(shows))
  const body = await evaluate('document.body.innerText')
  check('fio longo entre agentes (7 mensagens) mostra cada mensagem, sem details e sem contador "N mensagens"', visible.every(Boolean) && (await detailsCount()) === 0 && !/\d+ mensagens/.test(body), { visible, details: await detailsCount() })

  await seedFeed([
    { from: 'ember', to: 'vexa', text: 'Vexa, peça à Kairo e ao @sentry para revisar' },
    { from: 'vexa', to: 'ember', text: 'Combinado, falo com a Kairo e com o Oracle depois' },
  ])
  check('fio curto também mostra as duas mensagens sem details', (await shows('Vexa, peça à Kairo')) && (await shows('Combinado, falo com a Kairo')) && (await detailsCount()) === 0)

  await seedFeed([{ from: 'vexa', to: 'user', text: 'Só com o usuário' }])
  check('mensagem agente → usuário aparece sem details', (await shows('Só com o usuário')) && (await detailsCount()) === 0)
}

async function unknownId() {
  await evaluate(`(() => { const team = ${STORE('team')}; team.feed.splice(0); team.feed.push({ type: 'message', from: 'zzz', to: 'user', text: 'oi de id desconhecido', time: Date.now(), projectId: null }) })()`)
  await sleep(SETTLE_MS)
  const unknown = await evaluate(`({ shown: document.body.innerText.includes('zzz'), undefinedText: document.body.innerText.includes('undefined'), errors: window.__errors })`)
  check('mensagem de id desconhecido mostra o id como nome, sem "undefined" na tela e sem erro', unknown.shown && !unknown.undefinedText && unknown.errors.length === 0, unknown)
  check('nameOf/avatarOf de id desconhecido: nome = id e avatar = id em minúsculas', same(await evaluate(`[${STORE('roster')}.nameOf('zzz'), ${STORE('roster')}.avatarOf(' ZZZ ')]`), ['zzz', 'zzz']))
  await evaluate(`${STORE('team')}.feed.splice(0)`)
}

async function mentionRouting() {
  for (const [typed, to] of [['@kairo faça X', 'kairo'], ['@sentry revise Y', 'sentry'], ['@Sentry revise Z', 'sentry'], ['@oracle pesquise W', 'oracle']]) {
    const sentBefore = (await sentRequests()).length
    await focusComposer()
    await clearComposer()
    await typeText(typed)
    await pressEnter()
    const sent = await waitUntil(async () => ((await sentRequests()).length > sentBefore ? (await sentRequests()).at(-1) : null), SEND_TIMEOUT_MS)
    check(`"${typed}" entrega a ${to}`, sent?.to === to, sent)
    await waitIdle()
  }
}

async function startAndLeaderName() {
  const projectId = (await evaluate(PLAIN(`${STORE('projects')}.selected`))).id
  const item = { id: 'T50B-1', title: 'Item 50B', type: 'task', state: 'vinculado', tags: [], who: 'voce', by: 'Kayke', questions: [], micro: [], criteria: [], activity: [], links: [], column: 'Backlog' }
  await invoke('save_backlog_item', { projectId, item })
  await invoke('save_item_plan', { projectId, itemId: item.id, plan: { state: 'vinculado', plan: { id: item.id, name: item.title, meta: 'proposta aceita' }, proposal: 'Plano 50B', agent: 'ember' } })
  await evaluate(`${STORE('navigation')}.goTo('backlog')`)
  await sleep(SETTLE_MS * 2)
  await evaluate(`${STORE('backlog')}.load(${projectId})`)
  await sleep(SETTLE_MS * 3)
  const runButton = () => evaluate(`(() => { const b = ${RUN_BUTTON_EL}; return b ? { text: b.textContent.trim(), disabled: b.disabled } : null })()`)
  const notes = () => evaluate(PLAIN(`${STORE('backlog')}.items.find((entry) => entry.id === 'T50B-1')?.activity.map((entry) => entry.text) ?? []`))
  const sentNotes = async () => (await notes()).filter((text) => text.startsWith('Execução enviada para'))
  const dialogHasEmber = () => evaluate(`document.querySelector('[role="dialog"]')?.innerText.includes('Ember') ?? null`)
  const openModal = async () => {
    await evaluate(`${STORE('backlog')}.close(); ${STORE('backlog')}.open('T50B-1')`)
    await waitUntil(() => evaluate(`Boolean(${RUN_BUTTON_EL})`), SEND_TIMEOUT_MS)
    await sleep(SETTLE_MS)
  }

  await evaluate(`${STORE('roster')}.agents = []`)
  await openModal()
  const beforeRun = await runButton()
  const beforeEmber = await dialogHasEmber()
  check('antes do time carregar: modal abre sem exceção, Iniciar habilitado e sem "Ember" (nome cai no id)', beforeRun?.disabled === false && beforeEmber === false && (await errorCount()) === 0, { beforeRun, beforeEmber, errors: await evaluate('window.__errors') })
  await clickElement(RUN_BUTTON_EL)
  const sentBefore = await waitUntil(async () => (await sentNotes()).at(0) ?? null, SEND_TIMEOUT_MS)
  check('antes do time carregar: Iniciar envia à Ember e a nota usa o id ("Execução enviada para ember.")', sentBefore === 'Execução enviada para ember.', await notes())
  await waitIdle()
  await evaluate(`${STORE('roster')}.load()`)
  await sleep(SETTLE_MS)
  check('depois de roster.load(): o modal já aberto passa a mostrar "Ember" (leaderName reativo)', (await dialogHasEmber()) === true, await evaluate(`document.querySelector('[role="dialog"]')?.innerText.slice(0, 400)`))
  await evaluate(`${STORE('backlog')}.close(); ${STORE('backlog')}.moveTo('T50B-1', 'Ready')`)
  await openModal()
  await clickElement(RUN_BUTTON_EL)
  const sentAfter = await waitUntil(async () => ((await sentNotes()).includes('Execução enviada para Ember.') ? 'Execução enviada para Ember.' : null), SEND_TIMEOUT_MS)
  check('depois do time carregar: Iniciar envia à Ember e a nota usa o nome ("Execução enviada para Ember.")', sentAfter === 'Execução enviada para Ember.', await notes())
  await waitIdle()
  check('nenhum erro não tratado durante todo o roteiro', (await errorCount()) === 0, await evaluate('window.__errors'))
  await evaluate(`${STORE('backlog')}.close()`)
}

async function mutations() {
  await goToConversations()
  await evaluate(`${STORE('roster')}.agents = ${STORE('roster')}.agents.slice(0, 2)`)
  await sleep(SETTLE_MS)
  check('MUTAÇÃO time com 2 agentes: a verificação de cinco nomes na lista lateral fica vermelha', !same(await asideNames(), TEAM_NAMES), await asideNames())
  await evaluate(`${STORE('roster')}.agents = ${JSON.stringify(TEAM_AGENTS.slice().reverse())}`)
  await sleep(SETTLE_MS)
  check('MUTAÇÃO ordem invertida: a verificação de ordem fica vermelha', !same(await asideNames(), TEAM_NAMES), await asideNames())
  await evaluate(`${STORE('roster')}.agents = ${JSON.stringify(TEAM_AGENTS.map((agent) => ({ ...agent, avatar: 'quarzo' })))}`)
  await sleep(SETTLE_MS)
  check('MUTAÇÃO todos com o mesmo avatar: a verificação de avatares distintos fica vermelha', (await svgOf(0)) === (await svgOf(2)))
  await evaluate(`${STORE('roster')}.agents = ${JSON.stringify(TEAM_AGENTS)}`)
}

async function main() {
  mkdirSync(OUT_DIR, { recursive: true })
  await cdp.connect()
  await cdp.waitForAppMount()
  await selectBaseProject(evaluate)
  await installRequestLog()
  await goToConversations()
  await sourceAndSurfaces()
  await statesAndAvatars()
  await groupsRenderIndividually()
  await unknownId()
  await mentionRouting()
  await startAndLeaderName()
  await mutations()
  cdp.close()
  writeFileSync(`${OUT_DIR}/time-dinamico-resultados.json`, JSON.stringify(results, null, 2))
  const failed = results.filter((r) => !r.passed)
  console.log(`RESUMO | ${results.length - failed.length} de ${results.length} PASSOU`)
  process.exitCode = failed.length === 0 ? 0 : 1
}

main().catch((error) => {
  console.error(error)
  process.exitCode = 1
})
