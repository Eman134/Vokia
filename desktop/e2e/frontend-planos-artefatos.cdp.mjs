// E2E visual da VIS-1 (planos como artefatos). Uso (via frontend-planos-artefatos-rodar.sh): node e2e/frontend-planos-artefatos.cdp.mjs
// App Tauri real, banco isolado. O plano é criado pelos comandos reais (create_backlog_item, save_backlog_item, save_item_plan).
// Formas de falha cobertas: Planos ainda no trilho, sub-página ausente, estado vazio com texto antigo ou fora do centro,
// plano sem cabeçalho/etapas/critério marcável, etapa sem quem/4W/tarefa (mais pobre que o card do backlog), editar o
// Por quê de uma etapa sem chegar ao plano gravado ou perdendo modelo/apos, card do backlog sem resumo, texto de exemplo
// e rolagem horizontal.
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
const STAGE_WHY = 'O cliente precisa enviar o relatório por e-mail'
const EDITED_WHY = 'O financeiro arquiva o relatório mensal em PDF'
const PROPOSAL = [
  '#plano-pronto',
  SUMMARY,
  '#estimativa ~4h',
  '#lote 1|Gerar o PDF|Gerador de PDF pronto|Criar o gerador; Ligar ao botão',
  `#roteiro 1|quem:vexa~modelo:claude-sonnet~apos:0~ctx:${STAGE_WHY}~arq:src/pdf.ts, src/Report.vue~passo:Montar o layout~passo:Ligar ao botão~pronto:PDF abre sem erro~nao:Não mudar o relatório em tela`,
  '#lote 2|Testar a exportação|Exportação coberta por testes|Cobrir tabelas; Cobrir imagens',
  '#roteiro 2|quem:sentry~apos:1',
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
const { cdp, check, info, navigate, openConversation, viewport, pageText, buttonByLabel, screenshot, sleep } = run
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
await openConversation()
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
const PARENT_ARTICLE = `document.querySelector('article[aria-label="Plano de ${PARENT_TITLE}"]')`
// Cada etapa tem a sua aba: a primeira é a visão geral e só a etapa da aba ativa fica na tela.
const PLAN_TAB = (article, index) => `${article}?.querySelectorAll('[data-testid=plan-tabs] [role=tab]')[${index}]`
const STAGE = (article) => `${article}?.querySelector('[data-testid=plan-stage]')`
const readStage = (article) => evaluate(`(() => {
  const stages = ${article}?.querySelectorAll('[data-testid=plan-stage]') ?? []
  const stage = stages[0]
  if (!stage) return null
  return {
    shown: stages.length,
    text: stage.innerText.replace(/\\s+/g, ' '),
    who: stage.querySelector('[data-testid=plan-stage-who]')?.textContent.trim(),
    brief: stage.querySelector('[data-testid=plan-stage-brief]')?.innerText.replace(/\\s+/g, ' '),
  }
})()`)
const openPlanTab = async (article, index) => {
  await clickElement(PLAN_TAB(article, index))
  await sleep(200)
}
async function readStages(article) {
  const tabCount = await evaluate(`${article}?.querySelectorAll('[data-testid=plan-tabs] [role=tab]').length ?? 0`)
  const stages = []
  for (let index = 1; index < tabCount; index += 1) {
    await openPlanTab(article, index)
    stages.push(await readStage(article))
  }
  await openPlanTab(article, 0)
  return stages
}
const readArtifact = async () => {
  const overview = await evaluate(`(() => {
    const a = ${ARTICLE}
    if (!a) return null
    return {
      title: a.querySelector('h3')?.textContent.trim(),
      text: a.innerText.replace(/\\s+/g, ' '),
      tabs: [...a.querySelectorAll('[data-testid=plan-tabs] [role=tab]')].map((tab) => tab.innerText.replace(/\\s+/g, ' ').trim()),
      stagesOnOverview: a.querySelectorAll('[data-testid=plan-stage]').length,
      criteria: a.querySelectorAll('[data-testid=plan-criteria] input[type=checkbox]').length,
      count: ${JSON.stringify(listCount)},
    }
  })()`)
  return overview && { ...overview, stages: await readStages(ARTICLE) }
}
const artifact = await readArtifact()
info('artefato de plano', artifact)
check('(d) artefato de plano com cabeçalho (título do item) e resumo', artifact !== null && artifact.title.endsWith(ITEM_TITLE) && artifact.text.includes(SUMMARY), artifact)
check('(d) abas: visão geral seguida de uma aba por etapa, na ordem do plano', artifact !== null && artifact.tabs.length === 3 && artifact.tabs[1].includes('Gerar o PDF') && artifact.tabs[2].includes('Testar a exportação'), artifact?.tabs)
check('(d) a visão geral não repete as etapas e cada aba mostra só a sua etapa', artifact !== null && artifact.stagesOnOverview === 0 && artifact.stages.length === 2 && artifact.stages.every((stage) => stage?.shown === 1) && artifact.stages[0].text.includes('Gerar o PDF') && artifact.stages[1].text.includes('Testar a exportação'), artifact?.stages)
const first = artifact?.stages[0]
check('(d) etapa mostra quem assume e o 4W que vai na delegação', first !== undefined && /vexa/i.test(first.who ?? '') && first.brief.includes('O quê Gerador de PDF pronto') && first.brief.includes(`Por quê ${STAGE_WHY}`) && first.brief.includes('Onde src/pdf.ts src/Report.vue') && first.brief.includes('Quando no início'), first)
check('(d) etapa mostra a tarefa, os passos, o pronto quando e os limites', first !== undefined && ['Tarefa', 'Criar o gerador', 'Passos', 'Montar o layout', 'Pronto quando', 'PDF abre sem erro', 'Limites', 'Não mudar o relatório em tela'].every((part) => first.text.includes(part)), first?.text)
check('(d) etapa sem roteiro de ctx marca o Por quê como pendente e diz quando começa', artifact?.stages[1]?.brief.includes('Por quê a definir') && artifact?.stages[1]?.brief.includes('Quando depois da etapa 1'), artifact?.stages[1])
check('(d) contador mostra "2 artefatos"', artifact?.count === '2 artefatos', artifact?.count)
const checkbox = (index) => `document.querySelectorAll('article[aria-label="Plano de ${ITEM_TITLE}"] [data-testid=plan-criteria] input[type=checkbox]')[${index}]`
const initial = await evaluate(`${checkbox(0)}.checked`)
await clickElement(checkbox(0))
await sleep(200)
const marked = await evaluate(`${checkbox(0)}.checked`)
await clickElement(checkbox(0))
await sleep(200)
const unmarked = await evaluate(`${checkbox(0)}.checked`)
check('(d) critérios do plano marcáveis (marca e desmarca com clique real)', artifact?.criteria === 2 && initial === false && marked === true && unmarked === false, { criteria: artifact?.criteria, initial, marked, unmarked })
await screenshot('d-artefato-plano-leitura-1280')
await evaluate(`${PLAN_TAB(ARTICLE, 0)}.focus()`)
await cdp.send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'ArrowRight', code: 'ArrowRight', windowsVirtualKeyCode: 39 })
await cdp.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'ArrowRight', code: 'ArrowRight', windowsVirtualKeyCode: 39 })
await sleep(200)
const byKeyboard = await evaluate(`({ selected: ${PLAN_TAB(ARTICLE, 1)}.getAttribute('aria-selected'), focused: document.activeElement === ${PLAN_TAB(ARTICLE, 1)}, stage: ${STAGE(ARTICLE)}?.innerText.includes('Gerar o PDF') })`)
check('(d) seta para a direita leva o foco e a seleção à aba da etapa seguinte', byKeyboard.selected === 'true' && byKeyboard.focused && byKeyboard.stage, byKeyboard)
await screenshot('d-artefato-plano-aba-etapa-1280')

// (h) editar o Por quê da etapa 1 pela página: edição inline, sem modal, e o plano gravado mantém modelo e apos.
// O cartão de onboarding fica sobre a barra de salvar no canto direito: pular antes de clicar de verdade.
const SKIP_ONBOARDING = `[...document.querySelectorAll('button')].find((b) => b.textContent.trim() === 'Pular onboarding')`
if (await evaluate(`Boolean(${SKIP_ONBOARDING})`)) {
  await clickElement(SKIP_ONBOARDING)
  await sleep(300)
}
await openPlanTab(ARTICLE, 1)
await clickElement(`${STAGE(ARTICLE)}.querySelector('[data-testid=plan-stage-edit]')`)
await sleep(300)
const editor = await evaluate(`(() => {
  const form = document.querySelector('[data-testid=plan-editor]')
  return { open: Boolean(form), modal: Boolean(document.querySelector('[role=dialog][aria-modal=true]')), focused: document.activeElement?.dataset.testid, firstTitle: form?.querySelector('[data-testid=plan-editor-stage-title]')?.value }
})()`)
check('(h) editar etapa abre a edição no próprio documento, na aba da etapa e com o foco no título dela', editor.open && !editor.modal && editor.focused === 'plan-editor-stage-title' && editor.firstTitle === 'Gerar o PDF', editor)
const WHY_FIELD = `document.querySelectorAll('[data-testid=plan-editor] [data-testid=plan-editor-why]')[0]`
await evaluate(`(() => { const el = ${WHY_FIELD}; el.focus(); el.select(); })()`)
await cdp.send('Input.insertText', { text: EDITED_WHY })
await sleep(200)
await screenshot('h-artefato-plano-edicao-1280')
await clickElement(`document.querySelector('[data-testid=plan-editor-save]')`)
await sleep(SETTLE_MS * 2)
const afterEdit = await readArtifact()
const saved = await ok('get_artifact', { projectId: project.id, id: `plano-${created.id}` })
check('(h) depois de salvar o documento volta à leitura com o Por quê novo', (await evaluate(`!document.querySelector('[data-testid=plan-editor]')`)) && afterEdit?.stages[0]?.brief.includes(`Por quê ${EDITED_WHY}`), afterEdit?.stages[0])
check('(h) plano gravado tem o Por quê novo e mantém modelo, apos e os passos', saved.detail.includes(`ctx:${EDITED_WHY}`) && !saved.detail.includes(STAGE_WHY) && saved.detail.includes('modelo:claude-sonnet') && saved.detail.includes('apos:0') && saved.detail.includes('passo:Montar o layout~passo:Ligar ao botão'), saved.detail)
await clickElement(buttonByLabel('Voltar'))
await sleep(SETTLE_MS)
await clickElement(OPEN_PLAN(PARENT_TITLE))
await sleep(SETTLE_MS)
const parentHeader = await evaluate(`(() => {
  const a = ${PARENT_ARTICLE}
  if (!a) return null
  const bar = a.querySelector('[role=progressbar]')
  return { text: a.innerText.replace(/\\s+/g, ' '), bar: bar ? { now: bar.getAttribute('aria-valuenow'), style: bar.getAttribute('style') } : null }
})()`)
const progress = parentHeader && { ...parentHeader, stages: (await readStages(PARENT_ARTICLE)).map((stage) => stage?.text ?? '') }
check('(d) progresso total: "1 de 2 etapas feitas" e 50%', progress !== null && progress.text.includes(`${CHILDREN_DONE} de ${CHILD_TITLES.length} etapas feitas`) && progress.text.includes(`${PROGRESS_PERCENT}%`), progress?.text)
check('(d) barra de progresso total em 50%', progress?.bar !== null && String(progress?.bar?.now ?? progress?.bar?.style).includes(String(PROGRESS_PERCENT)), progress?.bar)
check('(d) cards filhos fora do protocolo também aparecem como etapas, com o seu andamento', progress !== null && CHILD_TITLES.every((title) => progress.stages.some((stage) => stage.includes(title))) && progress.stages.some((stage) => stage.includes('Ler o arquivo') && /concluído/i.test(stage)) && progress.stages.some((stage) => stage.includes('Validar as colunas') && /pendente/i.test(stage)) && !progress.stages.some((stage) => /\bvoce\b/.test(stage)), progress?.stages)
await screenshot('d-artefato-plano-filhos-1280')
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
