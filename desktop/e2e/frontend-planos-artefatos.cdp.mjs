// E2E visual da VIS-1 (planos como artefatos). Uso (via frontend-planos-artefatos-rodar.sh): node e2e/frontend-planos-artefatos.cdp.mjs
// App Tauri real, banco isolado. O plano é criado pelos comandos reais (create_backlog_item, save_backlog_item, save_item_plan).
// Formas de falha cobertas: Planos ainda no trilho, sub-página ausente, estado vazio com texto antigo ou fora do centro,
// plano sem cabeçalho/etapas/pai/critério marcável, card do backlog sem resumo, texto de exemplo e rolagem horizontal.
import { selectBaseProject } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'
import { STORE } from './store-acessor.mjs'

const OUT_DIR = process.env.OUT_DIR
const DESKTOP_WIDTH = 1280
const DESKTOP_HEIGHT = 800
const PHONE_WIDTH = 375
const SETTLE_MS = 600
const EMPTY_TITLE = 'Nenhum artefato'
const OLD_EMPTY_TITLE = 'Nenhum plano ainda'
const CENTER_TOLERANCE_PX = 24
const AREA_GAP_PX = 32
const SAMPLE_TEXT = /lorem|exemplo|mock|fulano|placeholder/i

const ITEM_TITLE = 'Exportar relatório em PDF'
const SUMMARY = 'Exportar o relatório mensal em PDF com as tabelas preservadas.'
const CRITERIA = [
  { id: 'c1', text: 'PDF abre sem erro', done: false },
  { id: 'c2', text: 'Mantém a formatação das tabelas', done: false },
]
const PARENT_TITLE = 'Importar planilha de clientes'
const CHILD_TITLES = ['Ler o arquivo', 'Validar as colunas']
const CHILDREN_DONE = 1
const PROGRESS_PERCENT = 50
const PROPOSAL = [
  '#plano-pronto',
  SUMMARY,
  '#estimativa ~4h',
  '#lote 1|Gerar o PDF|~2h|Criar o gerador; Ligar ao botão',
  '#lote 2|Testar a exportação|~2h|Cobrir tabelas; Cobrir imagens',
  '#risco Tabelas largas podem quebrar a página',
  '#etiquetas relatório, pdf',
].join('\n')

const run = createVisualRun({
  outDir: OUT_DIR,
  resultPath: 'e2e/RESULTADO-frontend-planos-artefatos.md',
  title: 'VIS-1 · Planos como artefatos (frontend)',
  scriptName: 'frontend-planos-artefatos.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/frontend-planos-artefatos-rodar.sh',
})
const { cdp, check, info, navigate, viewport, pageText, buttonByLabel, screenshot, sleep } = run
const { evaluate, invoke, clickElement } = cdp

async function ok(command, args) {
  const result = await invoke(command, args)
  if (result.err !== undefined) throw new Error(`${command} falhou: ${JSON.stringify(result.err)}`)
  return result.ok
}

await cdp.connect()
await cdp.waitForAppMount()
await viewport(DESKTOP_WIDTH, DESKTOP_HEIGHT)
const project = await selectBaseProject(evaluate)
await sleep(SETTLE_MS)

// (a) trilho sem Planos
await navigate('conversas')
await sleep(SETTLE_MS)
const labels = await evaluate(`[...document.querySelectorAll('button')].map((b) => (b.getAttribute('aria-label') || b.title || '').trim()).filter(Boolean)`)
check('(a) trilho sem item "Planos" e com "Artefatos"', !labels.some((label) => /^planos?$/i.test(label)) && labels.includes('Artefatos'), labels)

// (b) Artefatos com a sub-página Planos
await clickElement(buttonByLabel('Artefatos'))
await sleep(SETTLE_MS)
check('(b) clique real em "Artefatos" abre a página', (await evaluate(`${STORE('navigation')}.page`)) === 'canvas')
const plansTab = `[...document.querySelectorAll('button, [role=radio], [role=tab]')].find((b) => /^Planos\\b/.test(b.textContent.trim()))`
check('(b) sub-página "Planos" na navegação interna de Artefatos', await evaluate(`Boolean(${plansTab})`))
await clickElement(plansTab)
await sleep(300)
check('(b) clicar em "Planos" seleciona a sub-página', await evaluate(`${plansTab}.getAttribute('aria-pressed') === 'true' || ${plansTab}.getAttribute('aria-checked') === 'true' || ${plansTab}.getAttribute('aria-selected') === 'true'`))
await screenshot('b-artefatos-planos-1280')

// (c) vazio centralizado
const empty = await evaluate(`(() => {
  const title = [...document.querySelectorAll('*')].find((e) => e.children.length === 0 && e.textContent.trim() === ${JSON.stringify(EMPTY_TITLE)})
  if (!title) return null
  const box = title.getBoundingClientRect()
  const section = title.closest('section').getBoundingClientRect()
  const areaEl = (() => { for (let e = title.parentElement; e && e !== document.body; e = e.parentElement) if (getComputedStyle(e).flexGrow === '1') return e; return title.parentElement })()
  const area = areaEl.getBoundingClientRect()
  const filter = document.querySelector('[aria-label="Tipo de artefato"]')?.getBoundingClientRect()
  const freeTop = filter ? filter.bottom : section.top
  return { x: box.left + box.width / 2, y: box.top + box.height / 2, pageX: section.left + section.width / 2, areaY: area.top + area.height / 2, areaTop: area.top, areaBottom: area.bottom, freeTop, contentBottom: section.bottom - parseFloat(getComputedStyle(title.closest('section')).paddingBottom), oldText: document.body.innerText.includes(${JSON.stringify(OLD_EMPTY_TITLE)}) }
})()`)
check(`(c) sem plano mostra "${EMPTY_TITLE}" (e não "${OLD_EMPTY_TITLE}")`, empty !== null && !empty.oldText, empty)
check('(c) "Nenhum artefato" centralizado na horizontal', empty !== null && Math.abs(empty.x - empty.pageX) <= CENTER_TOLERANCE_PX, empty)
check('(c) "Nenhum artefato" centralizado na vertical da área, que ocupa o espaço livre da página', empty !== null && Math.abs(empty.y - empty.areaY) <= CENTER_TOLERANCE_PX && empty.areaTop - empty.freeTop <= AREA_GAP_PX && Math.abs(empty.contentBottom - empty.areaBottom) <= AREA_GAP_PX, empty)
check('(f) sem texto de exemplo (Artefatos vazio)', !SAMPLE_TEXT.test(await pageText()))
const emptyOverflow = await run.horizontalOverflow()
check('(g) 1280 px sem rolagem horizontal (Artefatos vazio)', !run.hasHorizontalScroll(emptyOverflow), emptyOverflow)

// (d) plano real no banco isolado
const created = await ok('create_backlog_item', { projectId: project.id, request: { title: ITEM_TITLE, description: 'Gerar PDF do relatório mensal', origin: 'usuario', links: [] } })
await ok('save_backlog_item', { projectId: project.id, item: { ...created, criteria: CRITERIA } })
await ok('save_item_plan', { projectId: project.id, itemId: created.id, plan: { state: 'proposto', proposal: PROPOSAL } })
// Plano com etapas filhas: itens filhos criados pelos comandos do app; uma etapa vai para Done e o pai guarda a contagem.
const parent = await ok('create_backlog_item', { projectId: project.id, request: { title: PARENT_TITLE, description: 'Importar clientes de uma planilha', origin: 'usuario', links: [] } })
for (const [index, childTitle] of CHILD_TITLES.entries()) {
  const child = await ok('create_backlog_item', { projectId: project.id, request: { title: childTitle, origin: 'usuario', links: [] } })
  await ok('save_backlog_item', { projectId: project.id, item: { ...child, parent: parent.id } })
  if (index < CHILDREN_DONE) await ok('move_backlog_item', { projectId: project.id, id: child.id, column: 'Done' })
}
await ok('save_backlog_item', { projectId: project.id, item: { ...parent, criteria: CRITERIA, children: { total: CHILD_TITLES.length, done: CHILDREN_DONE } } })
await ok('save_item_plan', { projectId: project.id, itemId: parent.id, plan: { state: 'proposto', proposal: PROPOSAL } })
await evaluate(`${STORE('backlog')}.load(${project.id})`)
await sleep(SETTLE_MS)
await navigate('canvas')
await sleep(SETTLE_MS)
const ARTIFACT_COUNT = `document.body.innerText.match(/\\d+ artefatos?/)?.[0]`
const OPEN_PLAN = (title) => `document.querySelector('button[aria-label="Abrir plano ${title}"]')`
const listCount = await evaluate(ARTIFACT_COUNT)
await clickElement(OPEN_PLAN(ITEM_TITLE))
await sleep(SETTLE_MS)
const ARTICLE = `document.querySelector('article[aria-label="Plano de ${ITEM_TITLE}"]')`
const artifact = await evaluate(`(() => {
  const a = ${ARTICLE}
  if (!a) return null
  return {
    title: a.querySelector('h3')?.textContent.trim(),
    text: a.innerText.replace(/\\s+/g, ' '),
    stages: [...a.querySelectorAll('section[aria-label=Etapas] > ol > li')].map((li) => li.innerText.replace(/\\s+/g, ' ')),
    criteria: a.querySelectorAll('input[type=checkbox]').length,
    count: ${JSON.stringify(listCount)},
  }
})()`)
info('artefato de plano', artifact)
check('(d) artefato de plano com cabeçalho (título do item) e resumo', artifact !== null && artifact.title === ITEM_TITLE && artifact.text.includes(SUMMARY), artifact)
check('(d) etapas como sub-artefatos, cada uma mostra o pai', artifact !== null && artifact.stages.length === 2 && artifact.stages.every((stage) => stage.includes(`↳ ${ITEM_TITLE}`)) && artifact.stages[0].includes('Gerar o PDF') && artifact.stages[1].includes('Testar a exportação'), artifact?.stages)
check('(d) contador mostra "2 artefatos"', artifact?.count === '2 artefatos', artifact?.count)
const checkbox = (index) => `document.querySelectorAll('article[aria-label="Plano de ${ITEM_TITLE}"] input[type=checkbox]')[${index}]`
const initial = await evaluate(`${checkbox(0)}.checked`)
await clickElement(checkbox(0))
await sleep(200)
const marked = await evaluate(`${checkbox(0)}.checked`)
await clickElement(checkbox(0))
await sleep(200)
const unmarked = await evaluate(`${checkbox(0)}.checked`)
check('(d) 2 critérios marcáveis (marca e desmarca com clique real)', artifact?.criteria === 2 && initial === false && marked === true && unmarked === false, { criteria: artifact?.criteria, initial, marked, unmarked })
await clickElement(buttonByLabel('Voltar'))
await sleep(SETTLE_MS)
await clickElement(OPEN_PLAN(PARENT_TITLE))
await sleep(SETTLE_MS)
const progress = await evaluate(`(() => {
  const a = document.querySelector('article[aria-label="Plano de ${PARENT_TITLE}"]')
  if (!a) return null
  const bar = a.querySelector('[role=progressbar]')
  const stages = [...a.querySelectorAll('section[aria-label=Etapas] > div > article')].map((li) => ({ text: li.innerText.replace(/\\s+/g, ' '), progressbar: Boolean(li.querySelector('[role=progressbar]')) }))
  return { text: a.innerText.replace(/\\s+/g, ' '), bar: bar ? { now: bar.getAttribute('aria-valuenow'), style: bar.getAttribute('style') } : null, stages }
})()`)
check('(d) progresso total: "1 de 2 etapas feitas" e 50%', progress !== null && progress.text.includes(`${CHILDREN_DONE} de ${CHILD_TITLES.length} etapas feitas`) && progress.text.includes(`${PROGRESS_PERCENT}%`), progress?.text)
check('(d) barra de progresso total em 50%', progress?.bar !== null && String(progress?.bar?.now ?? progress?.bar?.style).includes(String(PROGRESS_PERCENT)), progress?.bar)
check('(d) progresso por etapa: cada etapa mostra o seu andamento (feito/pendente) e a barra só aparece nas etapas que têm filhos', progress !== null && progress.stages.length === 2 && progress.stages.every((stage) => /feito|pendente/.test(stage.text) && stage.progressbar === /critérios dos filhos/.test(stage.text)), progress?.stages)
await screenshot('d-artefato-plano-1280')
const planOverflow = await run.horizontalOverflow()
check('(g) 1280 px sem rolagem horizontal (Artefatos com plano)', !run.hasHorizontalScroll(planOverflow), planOverflow)
check('(f) sem texto de exemplo (Artefatos com plano)', !SAMPLE_TEXT.test(await pageText()))

// (e) card do backlog
await navigate('backlog')
await sleep(SETTLE_MS)
const card = await evaluate(`(() => { const c = [...document.querySelectorAll('article')].find((a) => a.innerText.includes(${JSON.stringify(ITEM_TITLE)})); return c ? c.innerText.replace(/\\s+/g, ' ') : null })()`)
check('(e) card do backlog com resumo, nº de etapas e principais pontos', card !== null && card.includes(SUMMARY) && card.includes('2 etapas') && card.includes('Gerar o PDF') && card.includes('Testar a exportação'), card)
await screenshot('e-backlog-1280')
const backlogOverflow = await run.horizontalOverflow()
check('(g) 1280 px sem rolagem horizontal (Tasks)', !run.hasHorizontalScroll(backlogOverflow), backlogOverflow)

// (g) 375 px
await viewport(PHONE_WIDTH, DESKTOP_HEIGHT)
await sleep(SETTLE_MS)
await navigate('backlog')
await sleep(SETTLE_MS)
const backlogPhone = await run.horizontalOverflow()
await screenshot('g-backlog-375')
await navigate('canvas')
await sleep(SETTLE_MS)
const artifactsPhone = await run.horizontalOverflow()
await screenshot('g-artefatos-375')
check('(g) 375 px sem rolagem horizontal (Artefatos com plano)', !run.hasHorizontalScroll(artifactsPhone), artifactsPhone)
check('(g) 375 px sem rolagem horizontal (Tasks)', !run.hasHorizontalScroll(backlogPhone), backlogPhone)

cdp.close()
process.exit(run.report())
