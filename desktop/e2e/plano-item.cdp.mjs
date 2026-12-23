// E2E da Etapa 25 (plano do item). Uso (via plano-item-rodar.sh): node e2e/plano-item.cdp.mjs <pre|run|post|report> unica
// Roda no app Tauri de verdade com o CLI falso: "Pedir plano" faz send_request real e a resposta chega pelo feed real.
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { pageMountModal, pageSeed, pageUnmountModal } from './backlog-montagem.mjs'
import { createCdp, selectBaseProject, sleep } from './cdp-comum.mjs'
import { createKit, sameJson } from './apoio-fases.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2e25'
const OUT_DIR = process.env.PERSIST_OUT_DIR
const FAKE_DIR = process.env.FAKE_CLAUDE_DIR
const SETTLE_MS = 250
const POLL_MS = 200
const WAIT_TIMEOUT_MS = 30000
const SLOW_REPLY_MS = 2500
const NO_PLAN_TEXT = 'Este item ainda não tem plano. Os agentes só começam depois que ele tiver um.'
const PLAN_STEPS = ['Ler o item e o backlog', 'Ler memória e o grafo do código', 'Quebrar em lotes e tarefas', 'Estimar e escolher quem faz']
const PROPOSAL = 'Lote 1: criar a tabela.\nLote 2: ligar a tela.'
const PANEL = `document.querySelector('[data-testid="plan-panel"]')`

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: 'plano-item',
  resultPath: 'e2e/RESULTADO-plano-item.md',
  title: 'Etapa 25 · Plano do item (026)',
  scriptName: 'plano-item.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/plano-item-rodar.sh',
})
const { check } = kit
const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { evaluate, clickElement } = cdp
const pageRun = (fn, ...args) => evaluate(`(${fn.toString()})(...${JSON.stringify(args)})`)

const json = (expression) => evaluate(`JSON.parse(JSON.stringify(${expression}))`)
const BUTTON = (text) => `[...${PANEL}.querySelectorAll('button')].find((b) => b.textContent.trim() === ${JSON.stringify(text)})`
const panelText = () => evaluate(`${PANEL}?.innerText.replace(/\\s+/g, ' ').trim() ?? null`)
const planOf = (id) => json(`window.__bk.plan.planOf(${JSON.stringify(id)})`)
const feedLength = () => evaluate('window.__bk.team.feed.length')
const INTERPRETER_PREFIX = 'You extract a task definition'
const fakeCalls = () =>
  readFileSync(join(FAKE_DIR, 'fake-log.jsonl'), 'utf8').split('\n').filter(Boolean).map((line) => JSON.parse(line)).filter((call) => !call.role.startsWith(INTERPRETER_PREFIX))

const item = (id, title) => ({ id, title, type: 'task', state: 'vazio', tags: [], who: 'voce', by: 'Kayke' })
const ITEMS = [item('P-A', 'Plano A'), item('P-B', 'Plano B'), item('P-C', 'Plano C'), item('P-D', 'Falha'), item('P-E', 'Cancela'), item('P-F', 'Fila F'), item('P-G', 'Fila G')]

function resetFake(config) {
  mkdirSync(FAKE_DIR, { recursive: true })
  writeFileSync(join(FAKE_DIR, 'fake-log.jsonl'), '')
  writeFileSync(join(FAKE_DIR, 'fake-config.json'), JSON.stringify(config))
}

async function waitUntil(expressionJs, description) {
  const deadline = Date.now() + WAIT_TIMEOUT_MS
  while (Date.now() < deadline) {
    if (await evaluate(expressionJs)) return
    await sleep(POLL_MS)
  }
  throw new Error(`tempo esgotado: ${description}`)
}

async function openItem(id) {
  const seeded = await evaluate('window.__bk.backlog.items.length')
  if (seeded === 0) await pageRun(pageSeed, ITEMS, id)
  else {
    await evaluate('window.__bk.backlog.close()')
    await sleep(60)
    await evaluate(`window.__bk.backlog.open(${JSON.stringify(id)})`)
  }
  await sleep(SETTLE_MS)
}

const chipPressed = (label) => evaluate(`${BUTTON(label)}?.getAttribute('aria-pressed') ?? null`)

// Cada cenário parte de um app parado: sem fluxo de agente em andamento e sem resposta atrasada do cenário anterior.
async function quiesce() {
  await waitUntil(`window.__bk.team.thinkingAgent === undefined`, 'agentes ociosos')
  await sleep(SLOW_REPLY_MS + 1500)
  await waitUntil(`window.__bk.team.thinkingAgent === undefined`, 'agentes ociosos de novo')
}

async function semPlano() {
  await openItem('P-A')
  const text = await panelText()
  check('C1 item sem plano mostra o texto "Este item ainda não tem plano…"', text.includes(NO_PLAN_TEXT), text)
  check('C1 aba "Pedir a um agente" selecionada e "Vincular existente" não', (await chipPressed('Pedir a um agente')) === 'true' && (await chipPressed('Vincular existente')) === 'false')
  check('"Quem planeja": Ember (recomendada) marcada e Vexa disponível', (await chipPressed('Ember (recomendada)')) === 'true' && (await chipPressed('Vexa')) === 'false')
  check('"Profundidade": Completo marcado e Rápido disponível', (await chipPressed('Completo · com pesquisa')) === 'true' && (await chipPressed('Rápido · 1 lote')) === 'false')
  check('botão "Pedir plano à Ember" presente e habilitado', (await evaluate(`${BUTTON('Pedir plano à Ember')}?.disabled`)) === false)
  check('"Ajustar", "Abrir plano" e "Simular fim" não existem', !/Ajustar|Abrir plano|Simular fim/.test(await panelText()))
}

async function vincularSemEscolha() {
  await clickElement(BUTTON('Vincular existente'))
  await sleep(SETTLE_MS)
  const vincularText = await panelText()
  check('aba Vincular sem planos: "Nenhum plano ainda"', vincularText.includes('Nenhum plano ainda'), { vincularText, pressed: await chipPressed('Vincular existente') })
  check('C2 "Vincular plano" sem escolha: opacidade reduzida e aria-disabled', (await evaluate(`(() => { const b = ${BUTTON('Vincular plano')}; return b.classList.contains('opacity-50') && b.getAttribute('aria-disabled') === 'true' })()`)))
  await clickElement(BUTTON('Vincular plano'))
  await sleep(SETTLE_MS)
  check('C2 clicar em "Vincular plano" sem escolha não muda o estado', (await planOf('P-A')).state === 'vazio' && (await panelText()).includes(NO_PLAN_TEXT))
}

async function pedirPlanoReal() {
  resetFake({ delayMs: SLOW_REPLY_MS, script: [PROPOSAL] })
  await clickElement(BUTTON('Pedir a um agente'))
  const before = await feedLength()
  await clickElement(BUTTON('Pedir plano à Ember'))
  await sleep(800)
  check('diagnóstico: depois de pedir', true, { plan: await planOf('P-A'), text: (await panelText())?.slice(0, 300), calls: fakeCalls().map((c) => c.message.slice(0, 120)), thinking: await evaluate('window.__bk.team.thinkingAgent ?? null'), checking: await evaluate('window.__bk.team.checking') })
  await waitUntil(`window.__bk.plan.planOf('P-A').state === 'gerando'`, 'estado gerando')
  const text = await panelText()
  check('C4 depois de pedir: "Ember está escrevendo o plano" com as 4 etapas e "Cancelar"', text.includes('Ember está escrevendo o plano') && PLAN_STEPS.every((step) => text.includes(step)) && text.includes('Cancelar'), text)
  check('as etapas não têm percentual (sem progresso real inventado)', !/\d+\s*%/.test(text), text)
  await waitUntil(`window.__bk.plan.planOf('P-A').state === 'proposto'`, 'proposta')
  const calls = fakeCalls()
  check('C4 o pedido real chegou ao CLI da Ember com o prompt do plano (profundidade completa)', calls.length === 1 && calls[0].role.includes('You are Ember') && ['Triagem do item "Plano A"', 'Faça uma pesquisa completa', '#plano-pronto'].every((part) => calls[0].message.includes(part)), calls.map((call) => call.message.slice(-160)))
  const feed = await json('window.__bk.team.feed.slice(' + before + ').filter((e) => e.type === "message").map((e) => ({ from: e.from, to: e.to, text: e.text }))')
  check('o feed real ganhou o pedido do usuário e a resposta da Ember', feed.length >= 2 && feed.at(-1).from === 'ember' && feed.at(-1).to === 'user' && feed.at(-1).text === PROPOSAL, feed)
  const plan = await planOf('P-A')
  check('C4 ao chegar a resposta da Ember, a proposta é exatamente o texto dela', plan.state === 'proposto' && plan.proposal === PROPOSAL && plan.agent === 'ember', plan)
  const proposed = await panelText()
  check('o painel mostra "Proposta de Ember", o texto, "Aceitar e vincular" "Ajustar" e "Descartar" (PB-8: resposta sem marcadores vira proposta em texto cru)', proposed.includes('Proposta de Ember') && proposed.includes('Lote 1: criar a tabela.') && proposed.includes('Aceitar e vincular') && proposed.includes('Descartar') && proposed.includes('Ajustar'), proposed)
  await waitUntil(`window.__bk.team.thinkingAgent === undefined`, 'fim do fluxo da Ember')
}

async function aceitarEDesvincular() {
  await clickElement(BUTTON('Aceitar e vincular'))
  await sleep(SETTLE_MS)
  const plan = await planOf('P-A')
  check('aceitar leva a vinculado com nome do item e meta "proposta aceita"', plan.state === 'vinculado' && plan.plan.name === 'Plano A' && plan.plan.meta === 'proposta aceita', plan)
  const text = await panelText()
  check('o painel vinculado mostra nome, meta e "Desvincular" (sem "Abrir plano")', text.includes('Plano A') && text.includes('proposta aceita') && text.includes('Desvincular') && !text.includes('Abrir plano'), text)
  await clickElement(BUTTON('Desvincular'))
  await sleep(SETTLE_MS)
  check('C6 "Desvincular" volta a sem plano (sem plano escolhido na aba Vincular)', (await planOf('P-A')).state === 'vazio' && (await panelText()).includes(NO_PLAN_TEXT))
  await clickElement(BUTTON('Vincular existente'))
  await sleep(SETTLE_MS)
  check('C6 depois de desvincular, nenhum rádio vem marcado', (await evaluate(`${PANEL}.querySelectorAll('input[type="radio"]:checked').length`)) === 0)
}

async function vexaRapido() {
  resetFake({ delayMs: 400, script: ['Resposta do Vexa em um lote.'] })
  await openItem('P-B')
  await clickElement(BUTTON('Vexa'))
  await clickElement(BUTTON('Rápido · 1 lote'))
  await clickElement(BUTTON('Pedir plano à Vexa'))
  await waitUntil(`window.__bk.plan.planOf('P-B').state === 'proposto'`, 'proposta do Vexa')
  const calls = fakeCalls()
  check('pedido ao Vexa e profundidade rápida: prompt de pesquisa rápida ("Seja rápido: um lote") enviado ao Vexa', calls.length === 1 && calls[0].role.includes('You are Vexa') && ['Triagem do item "Plano B"', 'Seja rápido: um lote', '#plano-pronto'].every((part) => calls[0].message.includes(part)), calls.map((call) => call.message.slice(-120)))
  const plan = await planOf('P-B')
  check('a proposta é do Vexa e o painel diz "Proposta de Vexa"', plan.agent === 'vexa' && plan.proposal === 'Resposta do Vexa em um lote.' && (await panelText()).includes('Proposta de Vexa'), plan)
  await waitUntil(`window.__bk.team.thinkingAgent === undefined`, 'fim do fluxo do Vexa')
  await clickElement(BUTTON('Descartar'))
  await sleep(SETTLE_MS)
  check('C5 "Descartar" volta a sem plano e nada fica vinculado', (await planOf('P-B')).state === 'vazio' && (await panelText()).includes(NO_PLAN_TEXT) && (await json('window.__bk.plan.plans.map((p) => p.id)')).join() === 'P-A')
}

async function vincularExistente() {
  await openItem('P-C')
  await clickElement(BUTTON('Vincular existente'))
  await sleep(SETTLE_MS)
  const listed = await evaluate(`[...${PANEL}.querySelectorAll('li')].map((li) => li.innerText.replace(/\\s+/g, ' ').trim())`)
  check('a lista de planos traz o plano aceito antes (nome e meta)', sameJson(listed, ['Plano A proposta aceita']), listed)
  await clickElement(BUTTON('Vincular plano'))
  check('sem escolher, "Vincular plano" não vincula', (await planOf('P-C')).state === 'vazio')
  await clickElement(`${PANEL}.querySelector('input[type="radio"]')`)
  await sleep(SETTLE_MS)
  check('escolher o rádio tira a opacidade reduzida do botão', (await evaluate(`${BUTTON('Vincular plano')}.classList.contains('opacity-50')`)) === false)
  await clickElement(BUTTON('Vincular plano'))
  await sleep(SETTLE_MS)
  const plan = await planOf('P-C')
  check('C3 com plano escolhido, "Vincular plano" leva a vinculado com nome e meta', plan.state === 'vinculado' && plan.plan.name === 'Plano A' && plan.plan.meta === 'proposta aceita', plan)
  await clickElement(BUTTON('Desvincular'))
  await sleep(SETTLE_MS)
}

async function erroReal() {
  resetFake({ fail: { match: 'Triagem do item "Falha"', text: 'boom: falha injetada' } })
  await openItem('P-D')
  await clickElement(BUTTON('Pedir plano à Ember'))
  await waitUntil(`window.__bk.plan.planOf('P-D').state === 'vazio' && window.__bk.plan.planOf('P-D').error !== undefined`, 'erro do pedido volta a vazio')
  const plan = await planOf('P-D')
  check('erro real do CLI não deixa o painel em "gerando": volta a sem plano com a mensagem', plan.state === 'vazio' && typeof plan.error === 'string' && plan.error.length > 0, plan)
  const text = await panelText()
  check('o painel mostra o erro e o botão de pedir de novo', text.includes(plan.error) && text.includes('Pedir plano à Ember'), text)
  await waitUntil(`window.__bk.team.thinkingAgent === undefined`, 'fim do fluxo com erro')
}

async function cancelarComRespostaTardia() {
  resetFake({ delayMs: SLOW_REPLY_MS, script: ['Resposta tardia da Ember'] })
  await openItem('P-E')
  const before = await feedLength()
  await clickElement(BUTTON('Pedir plano à Ember'))
  await waitUntil(`window.__bk.plan.planOf('P-E').state === 'gerando'`, 'gerando')
  await clickElement(BUTTON('Cancelar'))
  await sleep(SETTLE_MS)
  check('Cancelar volta a sem plano na hora', (await planOf('P-E')).state === 'vazio' && (await panelText()).includes(NO_PLAN_TEXT))
  await waitUntil(`window.__bk.team.feed.some((e, i) => i >= ${before} && e.type === 'message' && e.from === 'ember' && e.to === 'user') && window.__bk.team.thinkingAgent === undefined`, 'resposta tardia no feed')
  await sleep(SETTLE_MS * 2)
  const late = await planOf('P-E')
  check('a resposta tardia da Ember chega ao feed mas não vira proposta do item cancelado', late.state === 'vazio' && late.proposal === undefined, late)
}

async function pedirDepoisDeCancelar() {
  resetFake({ delayMs: SLOW_REPLY_MS, script: ['Resposta tardia do item cancelado', 'Resposta do item novo'] })
  await openItem('P-F')
  const tClick = Date.now()
  await clickElement(BUTTON('Pedir plano à Ember'))
  await waitUntil(`window.__bk.plan.planOf('P-F').state === 'gerando'`, 'F gerando')
  await clickElement(BUTTON('Cancelar'))
  await openItem('P-G')
  const blocked = await evaluate(`${BUTTON('Pedir plano à Ember')}.disabled`)
  const busy = await json('({ thinking: window.__bk.team.thinkingAgent?.id ?? null, checking: window.__bk.team.checking, states: window.__bk.team.states })')
  check('depois de Cancelar, com o fluxo da Ember ainda rodando, o botão de pedir de outro item fica desabilitado', blocked === true, { blocked, busy })
  if (blocked) return
  await clickElement(BUTTON('Pedir plano à Ember'))
  await waitUntil(`window.__bk.plan.planOf('P-G').state === 'proposto' || window.__bk.plan.planOf('P-G').state === 'vazio'`, 'resposta para o item novo')
  const novo = await planOf('P-G')
  check('a resposta tardia do item cancelado não vira a proposta do item novo (que pediu à mesma Ember)', novo.proposal !== 'Resposta tardia do item cancelado', novo)
  await waitUntil(`window.__bk.team.thinkingAgent === undefined`, 'fim dos fluxos')
}

async function respostasDeOutros() {
  await evaluate(`['P-F', 'P-G'].forEach((id) => window.__bk.plan.discard(id))`)
  resetFake({ delayMs: SLOW_REPLY_MS, script: ['Proposta real da Ember'] })
  await openItem('P-A')
  await clickElement(BUTTON('Pedir plano à Ember'))
  await waitUntil(`window.__bk.plan.planOf('P-A').state === 'gerando'`, 'gerando')
  await evaluate(`window.__bk.team.feed.push({ type: 'message', from: 'vexa', to: 'user', text: 'Vexa falando sozinho', time: Date.now() }, { type: 'message', from: 'user', to: 'ember', text: 'eco do usuário', time: Date.now() }, { type: 'message', from: 'ember', to: 'vexa', text: 'Ember para Vexa', time: Date.now() })`)
  await sleep(SETTLE_MS)
  const meanwhile = await planOf('P-A')
  check('resposta de outro agente, do usuário e mensagem entre agentes não viram proposta (segue "gerando")', meanwhile.state === 'gerando' && meanwhile.proposal === undefined, meanwhile)
  await waitUntil(`window.__bk.plan.planOf('P-A').state === 'proposto'`, 'proposta real')
  check('só a resposta da Ember ao usuário vira a proposta', (await planOf('P-A')).proposal === 'Proposta real da Ember')
  await waitUntil(`window.__bk.team.thinkingAgent === undefined`, 'fim')
  await clickElement(BUTTON('Descartar'))
  await sleep(SETTLE_MS)
}

async function doisItensComAgentesDiferentes() {
  await evaluate(`['P-A', 'P-B', 'P-C', 'P-D', 'P-E', 'P-F', 'P-G'].forEach((id) => window.__bk.plan.discard(id))`)
  resetFake({ delayMs: 15000 })
  await openItem('P-F')
  const tClick = Date.now()
  await clickElement(BUTTON('Pedir plano à Ember'))
  await waitUntil(`window.__bk.plan.planOf('P-F').state === 'gerando'`, 'F gerando')
  await evaluate(`window.__bk.plan.request('P-G', 'ember', 'rapido')`)
  await sleep(SETTLE_MS)
  check('segundo item pedindo o mesmo agente enquanto o primeiro gera é ignorado (nenhuma troca de propostas)', (await planOf('P-G')).state === 'vazio' && (await planOf('P-F')).state === 'gerando', { g: await planOf('P-G') })
  await evaluate(`window.__bk.plan.request('P-G', 'vexa', 'rapido')`)
  await sleep(SETTLE_MS)
  check('dois itens gerando ao mesmo tempo, com agentes diferentes (Ember e Vexa)', (await planOf('P-F')).state === 'gerando' && (await planOf('P-G')).state === 'gerando', { elapsedMs: Date.now() - tClick, f: await planOf('P-F'), g: await planOf('P-G'), calls: fakeCalls().map((call) => call.role.slice(0, 20)) })
  await waitUntil(`window.__bk.plan.planOf('P-F').state === 'proposto' && window.__bk.plan.planOf('P-G').state === 'proposto'`, 'as duas propostas')
  const f = await planOf('P-F')
  const g = await planOf('P-G')
  check('cada proposta vai para o item do seu agente, sem troca (o CLI falso ecoa o título do item)', f.agent === 'ember' && f.proposal.includes('"Fila F"') && g.agent === 'vexa' && g.proposal.includes('"Fila G"'), { f, g })
}

async function main() {
  await cdp.connect()
  try {
    await cdp.waitForAppMount()
    await sleep(SETTLE_MS * 2)
    await selectBaseProject(evaluate)
    await evaluate(`document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('projects').load()`)
    await pageRun(pageMountModal)
    const scenarios = [semPlano, vincularSemEscolha, pedirPlanoReal, aceitarEDesvincular, vexaRapido, vincularExistente, erroReal, cancelarComRespostaTardia, pedirDepoisDeCancelar, respostasDeOutros, doisItensComAgentesDiferentes]
    for (const scenario of scenarios) {
      await quiesce()
      try {
        await scenario()
      } catch (error) {
        check(`cenário ${scenario.name} roda até o fim`, false, String(error.stack ?? error))
      }
    }
    await pageRun(pageUnmountModal)
  } finally {
    cdp.close()
  }
}

const PRE = () => kit.resetDataDir()
const POST = () => {}

if (MODE === 'report') kit.report()
else if (MODE === 'restore') kit.restoreDirAcl()
else if (MODE === 'pre') PRE()
else if (MODE === 'post') POST()
else if (MODE === 'run') {
  main().catch((error) => {
    check('erro de execução', false, String(error.stack ?? error))
    process.exitCode = 1
  })
} else throw new Error(`modo desconhecido: ${MODE} ${PHASE}`)
