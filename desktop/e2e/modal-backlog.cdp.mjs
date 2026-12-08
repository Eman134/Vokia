// E2E da Etapa 24 (modal do item do backlog). Uso (via modal-rodar.sh): node e2e/modal-backlog.cdp.mjs <pasta de saída>
// Monta BacklogItemModal por import dinâmico no app de teste (mocks do Tauri) e semeia useBacklog().items.
import { rmSync } from 'node:fs'
import { join } from 'node:path'
import { pageMountModal, pageSeed, pageUnmountModal } from './backlog-montagem.mjs'
import { createCdp, sleep } from './cdp-comum.mjs'
import { createKit, sameJson } from './apoio-fases.mjs'

const OUT_DIR = process.argv[2] ?? 'e2e/evidencias-modal'
const SETTLE_MS = 250
const PHASE = 'modal'
const kit = createKit({
  identifier: 'modal',
  dataDir: undefined,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-modal.md',
  title: 'Etapa 24 · Modal do item do backlog (025)',
  scriptName: 'modal-backlog.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/modal-rodar.sh',
})
const { check } = kit
const cdp = createCdp({ port: process.env.MODAL_CDP_PORT, appUrlPrefix: process.env.MODAL_APP_URL, mountTimeoutMs: 60000 })
const { send, evaluate, clickElement } = cdp
const pageRun = (fn, ...args) => evaluate(`(${fn.toString()})(...${JSON.stringify(args)})`)

const DIALOG = `document.querySelector('[role="dialog"]')`
const TEXTS = (nodesJs) => `[...${nodesJs}].map((node) => node.textContent.replace(/\\s+/g, ' ').trim())`
// Os botões/itens que ficam sob o <h3> de uma seção do modal (a seção é o pai do h3).
const SECTION = (title) => `[...document.querySelectorAll('[role="dialog"] h3')].find((h) => h.textContent.trim() === '${title}')?.parentElement`
const BUTTON_BY_TEXT = (scope, text) => `[...${scope}.querySelectorAll('button')].find((b) => b.textContent.trim() === ${JSON.stringify(text)})`
const press = (key, code, vk, modifiers = 0) =>
  send('Input.dispatchKeyEvent', { type: 'keyDown', key, code, windowsVirtualKeyCode: vk, modifiers }).then(() => send('Input.dispatchKeyEvent', { type: 'keyUp', key, code, windowsVirtualKeyCode: vk, modifiers }))

const SCRIPT_OK = { context: 'Contexto da tarefa', files: ['src/a.ts'], steps: ['Passo 1', 'Passo 2'], done: ['Pronto quando X'], limits: ['Não mexer em Y'] }
const base = (extra) => ({ id: 'BKL-1', title: 'Item do teste', type: 'task', state: 'vazio', tags: [], who: 'voce', by: 'Kayke', origin: 'usuario', ...extra })

async function show(item) {
  await pageRun(pageSeed, [item], item.id)
  await sleep(SETTLE_MS)
}
const textsOf = (nodesJs) => evaluate(TEXTS(nodesJs))
const moveChips = () => textsOf(`${SECTION('Mover para')}.querySelectorAll('button')`)
const sectionText = (title) => evaluate(`${SECTION(title)}?.innerText.replace(/\\s+/g, ' ').trim() ?? null`)

async function criterio1e2() {
  await show(base({ column: 'Ready' }))
  const ready = await moveChips()
  check('C1 Ready: "Mover para" lista Backlog e Done, não Ready', sameJson(ready, ['Backlog', 'Done']), ready)
  check('C1 Ready: sem o aviso de colunas automáticas', !(await sectionText('Mover para')).includes('andam sozinhos'))

  for (const column of ['In progress', 'In review']) {
    await show(base({ column }))
    const chips = await moveChips()
    check(`C2 ${column}: lista Backlog, Ready e Done`, sameJson(chips, ['Backlog', 'Ready', 'Done']), chips)
    check(`C2 ${column}: mostra "In progress e In review andam sozinhos"`, (await sectionText('Mover para')).includes('In progress e In review andam sozinhos'))
  }
  await show(base({}))
  const initial = await moveChips()
  check('coluna padrão (Backlog): oferece Ready e Done, nunca In progress nem In review', sameJson(initial, ['Ready', 'Done']), initial)
  await clickElement(BUTTON_BY_TEXT(SECTION('Mover para'), 'Done'))
  await sleep(SETTLE_MS)
  const afterMove = await moveChips()
  check('mover para Done troca a coluna na store e a lista passa a oferecer Backlog e Ready', sameJson(afterMove, ['Backlog', 'Ready']) && (await evaluate('window.__bk.backlog.items[0].column')) === 'Done', afterMove)
  await evaluate(`window.__bk.backlog.moveTo('BKL-1', 'In progress')`)
  check('moveTo recusa In progress (coluna automática) e a atual', (await evaluate('window.__bk.backlog.items[0].column')) === 'Done')
}

async function criterio3() {
  await show(base({ tags: ['ui', 'cliente'] }))
  await clickElement(BUTTON_BY_TEXT(DIALOG, '+ etiqueta'))
  await sleep(SETTLE_MS)
  const offered = await textsOf(`document.querySelectorAll('[role="dialog"] button')`)
  const options = offered.filter((text) => text.startsWith('+ ') && text !== '+ etiqueta')
  check('C3 "+ etiqueta" não oferece "interface" nem "pedido de cliente"', !options.includes('+ interface') && !options.includes('+ pedido de cliente'), options)
  check('C3 oferece as outras cinco etiquetas', sameJson(options, ['+ bug', '+ urgente', '+ backend', '+ ideia', '+ dívida técnica']), options)
  check('o painel de "+ etiqueta" tem o campo "Nova etiqueta" (texto livre, PB-4) no lugar do texto "ou digite uma nova"', !(await evaluate(`${DIALOG}.innerText`)).includes('ou digite uma nova') && (await evaluate(`${DIALOG}.querySelectorAll('input[aria-label="Nova etiqueta"]').length`)) === 1)
  await clickElement(BUTTON_BY_TEXT(DIALOG, '+ bug'))
  await sleep(SETTLE_MS)
  const added = await evaluate('JSON.parse(JSON.stringify(window.__bk.backlog.items[0].tags))')
  check('escolher "+ bug" adiciona a etiqueta ao item', sameJson(added, ['ui', 'cliente', 'bug']), added)
  await clickElement(`${DIALOG}.querySelector('button[aria-label="Remover interface"]')`)
  await sleep(SETTLE_MS)
  const removed = await evaluate('JSON.parse(JSON.stringify(window.__bk.backlog.items[0].tags))')
  check('o × de "interface" (aria-label "Remover interface") remove só essa etiqueta', sameJson(removed, ['cliente', 'bug']), removed)
}

async function criterio4() {
  const questions = [
    { id: 'q1', text: 'Qual meio de pagamento?', options: ['Pix', 'Cartão'], selected: 'Pix' },
    { id: 'q2', text: 'Quem aprova?', options: ['Líder', 'Dono'] },
  ]
  await show(base({ state: 'triagem', questions }))
  const group = (index) => `[...${DIALOG}.querySelectorAll('h3')].find((h) => h.textContent.includes('Perguntas'))?.parentElement.children[${index + 1}]`
  const pressedIn = (index) => textsOf(`${group(index)}.querySelectorAll('button[aria-pressed="true"]')`)
  check('pergunta com resposta inicial marca só a escolhida', sameJson(await pressedIn(0), ['Pix']), await pressedIn(0))
  await clickElement(BUTTON_BY_TEXT(group(0), 'Cartão'))
  await sleep(SETTLE_MS)
  check('C4 selecionar "Cartão" marca a nova e desmarca a anterior', sameJson(await pressedIn(0), ['Cartão']), await pressedIn(0))
  await clickElement(BUTTON_BY_TEXT(group(0), 'Outro…'))
  await sleep(SETTLE_MS)
  check('"Outro…" marca só ela (nunca duas opções)', sameJson(await pressedIn(0), ['Outro…']), await pressedIn(0))
  await clickElement(BUTTON_BY_TEXT(group(1), 'Dono'))
  await sleep(SETTLE_MS)
  check('responder a outra pergunta não mexe na primeira', sameJson(await pressedIn(0), ['Outro…']) && sameJson(await pressedIn(1), ['Dono']))
  await clickElement(BUTTON_BY_TEXT(group(0), 'Pix'))
  await sleep(SETTLE_MS)
  check('voltar de "Outro…" para uma opção normal mantém uma só marcada', sameJson(await pressedIn(0), ['Pix']), await pressedIn(0))
}

async function criterio5() {
  const task = (id, title, script) => ({ id, title, who: 'Vexa', model: 'sonnet', status: 'proposta', script })
  const micro = [
    task('m1', 'Primeira micro-tarefa', SCRIPT_OK),
    task('m2', 'Segunda micro-tarefa', { ...SCRIPT_OK, context: 'Outro contexto' }),
    task('m3', 'Sem contexto', { ...SCRIPT_OK, context: '  ' }),
    task('m4', 'Sem arquivos', { ...SCRIPT_OK, files: [] }),
    task('m5', 'Um passo só', { ...SCRIPT_OK, steps: ['Só um'] }),
    task('m6', 'Sem critério de pronto', { ...SCRIPT_OK, done: [] }),
    task('m7', 'Sem limites', { ...SCRIPT_OK, limits: [] }),
  ]
  await show(base({ type: 'feature', micro }))
  const titles = await textsOf(`${DIALOG}.querySelectorAll('button[aria-expanded]')`)
  check('micro-tarefas com roteiro incompleto não aparecem (sem contexto, arquivos, ≥2 passos, critério ou limites)', titles.length === 2 && titles[0].includes('Primeira') && titles[1].includes('Segunda'), titles)
  const expanded = await evaluate(`[...${DIALOG}.querySelectorAll('button[aria-expanded]')].map((b) => b.getAttribute('aria-expanded'))`)
  check('começa aberta só a primeira micro-tarefa', sameJson(expanded, ['true', 'false']), expanded)
  const headings = () => textsOf(`${DIALOG}.querySelectorAll('h5')`)
  const open = ['Recebe de contexto', 'Pode mexer só em', 'Passos', 'Pronto quando', 'Não pode']
  check('C5 a micro-tarefa aberta mostra as 5 seções do roteiro', sameJson(await headings(), open), await headings())
  await clickElement(`${DIALOG}.querySelectorAll('button[aria-expanded]')[1]`)
  await sleep(SETTLE_MS)
  check('C5 clicar no cabeçalho da fechada abre as 5 seções dela (agora 10 no total)', sameJson(await headings(), [...open, ...open]), (await headings()).length)
  await clickElement(`${DIALOG}.querySelectorAll('button[aria-expanded]')[0]`)
  await sleep(SETTLE_MS)
  check('clicar de novo na aberta fecha só ela (▸) e deixa a outra (▾)', sameJson(await evaluate(`[...${DIALOG}.querySelectorAll('button[aria-expanded]')].map((b) => b.textContent.trim()[0])`), ['▸', '▾']))
  const bodies = await textsOf(`${DIALOG}.querySelectorAll('h5 + p, h5 + ul')`)
  check('conteúdo do roteiro é o do item (contexto da segunda)', bodies[0] === 'Outro contexto', bodies)
}

async function criterio6() {
  await show(base({ criteria: [{ id: 'c1', text: 'Critério um', done: false }, { id: 'c2', text: 'Critério dois', done: true }] }))
  const struck = () => evaluate(`[...${DIALOG}.querySelectorAll('li label span')].map((s) => s.classList.contains('line-through'))`)
  check('critério feito já vem riscado e o pendente não', sameJson(await struck(), [false, true]), await struck())
  await clickElement(`${DIALOG}.querySelectorAll('li input[type="checkbox"]')[0]`)
  await sleep(SETTLE_MS)
  const decoration = await evaluate(`getComputedStyle(${DIALOG}.querySelectorAll('li label span')[0]).textDecorationLine`)
  check('C6 marcar o critério o deixa riscado (classe e text-decoration: line-through)', sameJson(await struck(), [true, true]) && decoration === 'line-through', decoration)
  await clickElement(`${DIALOG}.querySelectorAll('li input[type="checkbox"]')[0]`)
  await sleep(SETTLE_MS)
  check('desmarcar tira o risco', sameJson(await struck(), [false, true]))
}

async function foco() {
  await pageRun(pageSeed, [], null)
  await evaluate(`(() => { const b = document.createElement('button'); b.id = 'e2e-origem'; b.textContent = 'origem'; document.body.append(b); b.focus() })()`)
  await show(base({}))
  check('abre com role="dialog" e aria-modal="true"', (await evaluate(`${DIALOG}.getAttribute('aria-modal')`)) === 'true')
  check('o título nomeia o diálogo (aria-labelledby aponta para o h2)', (await evaluate(`document.getElementById(${DIALOG}.getAttribute('aria-labelledby'))?.textContent`)) === 'Item do teste')
  check('o foco entra no diálogo ao abrir', await evaluate(`document.activeElement === ${DIALOG}`))
  const focusables = await evaluate(`[...${DIALOG}.querySelectorAll('button, input, [href], [tabindex]:not([tabindex="-1"])')].length`)
  await evaluate(`${DIALOG}.querySelectorAll('button')[${focusables - 1}].focus()`)
  await press('Tab', 'Tab', 9)
  check('Tab no último foco volta ao primeiro (foco preso no diálogo)', await evaluate(`document.activeElement === ${DIALOG}.querySelector('button')`))
  await press('Tab', 'Tab', 9, 8)
  check('Shift+Tab no primeiro vai ao último botão habilitado (foco preso; a ação principal desabilitada sai da ordem de foco)', await evaluate(`document.activeElement === [...${DIALOG}.querySelectorAll('button:not([disabled])')].at(-1)`), await evaluate(`({ tag: document.activeElement?.tagName, text: document.activeElement?.textContent.trim().slice(0, 30), last: [...${DIALOG}.querySelectorAll('button:not([disabled])')].at(-1)?.textContent.trim().slice(0, 30) })`))

  await evaluate(`${DIALOG}.focus()`)
  await press('Escape', 'Escape', 27)
  await sleep(SETTLE_MS)
  check('Esc fecha o modal (openId nulo e diálogo fora do DOM)', (await evaluate('window.__bk.backlog.openId')) === null && (await evaluate(`${DIALOG}`)) === null)
  check('ao fechar, o foco volta a quem abriu', await evaluate(`document.activeElement?.id === 'e2e-origem'`))

  await show(base({ tags: ['bug'] }))
  await clickElement(BUTTON_BY_TEXT(DIALOG, '+ etiqueta'))
  await sleep(SETTLE_MS)
  const mouse = { x: 4, y: 4, button: 'left', clickCount: 1 }
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseMoved' })
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mousePressed' })
  await send('Input.dispatchMouseEvent', { ...mouse, type: 'mouseReleased' })
  await sleep(SETTLE_MS)
  check('clicar no fundo (fora do diálogo) fecha o modal', (await evaluate('window.__bk.backlog.openId')) === null)

  await show(base({ tags: ['bug'] }))
  check('reabrir começa com a lista de "+ etiqueta" fechada (sem estado sujo: nenhum campo "Nova etiqueta")', (await evaluate(`${DIALOG}.querySelectorAll('input[aria-label="Nova etiqueta"]').length`)) === 0)
  await clickElement(`${DIALOG}`)
  check('clicar dentro do diálogo não fecha', (await evaluate('window.__bk.backlog.openId')) === 'BKL-1')
  await clickElement(BUTTON_BY_TEXT(DIALOG, 'Fechar'))
  await sleep(SETTLE_MS)
  check('botão Fechar fecha', (await evaluate('window.__bk.backlog.openId')) === null)
  await evaluate(`document.getElementById('e2e-origem').remove()`)
}

async function estadosERodape() {
  const states = {
    triagem: { chip: 'Triagem', main: 'Responder à líder', hint: 'A líder lê o código e a memória, pergunta o que faltar e desdobra a feature.' },
    vazio: { chip: 'Não triado', main: 'Mandar para a triagem', hint: 'Mande para a triagem da líder ou vincule um plano que já existe.' },
    gerando: { chip: 'Escrevendo plano', main: 'Ver o plano em andamento', hint: 'Atualiza sozinho enquanto o agente escreve.' },
    proposto: { chip: 'Proposta', main: 'Ver a proposta', hint: 'Aprove ou ajuste antes de o time começar.' },
    vinculado: { chip: 'Pronto para o time', main: 'Iniciar', hint: 'Os cards entram no kanban do time.' },
  }
  for (const [state, expected] of Object.entries(states)) {
    await show(base({ state }))
    const header = await evaluate(`${DIALOG}.querySelector('header').innerText.replace(/\\s+/g, ' ')`)
    const footer = await textsOf(`${DIALOG}.querySelectorAll('footer button')`)
    const planHint = await sectionText('Plano')
    check(`estado ${state}: chip "${expected.chip}", ação principal "${expected.main}", rodapé com os chips de "Mover para" (Ready, Done), "Abrir conversas" (sem "Ver replay") e a ação principal, e dica do plano`, header.includes(expected.chip) && sameJson(footer, ['Ready', 'Done', 'Abrir conversas', expected.main]) && planHint.includes(expected.hint), { header, footer })
  }
  await show(base({ state: 'proposto' }))
  const mainDisabled = await evaluate(`[...${DIALOG}.querySelectorAll('footer button')].find((b) => b.textContent.trim() === 'Ver a proposta').disabled`)
  await clickElement(BUTTON_BY_TEXT(`${DIALOG}.querySelector('footer')`, 'Ver a proposta')).catch(() => null)
  check('em "proposto" a ação principal ("Ver a proposta") fica desabilitada (só "Rodar" habilita, Etapa 54), não emite evento e não fecha o modal; o evento replay deixou de existir', mainDisabled === true && sameJson(await evaluate('window.__bk.events'), []) && (await evaluate('window.__bk.backlog.openId')) === 'BKL-1', { mainDisabled, events: await evaluate('window.__bk.events'), openId: await evaluate('window.__bk.backlog.openId') })
  const NAVIGATION = `document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('navigation')`
  await clickElement(BUTTON_BY_TEXT(`${DIALOG}.querySelector('footer')`, 'Abrir conversas'))
  await sleep(SETTLE_MS)
  check('"Abrir conversas" fecha o modal (openId nulo, diálogo fora do DOM) e navega para Conversas', (await evaluate('window.__bk.backlog.openId')) === null && (await evaluate(`${DIALOG}`)) === null && (await evaluate(`${NAVIGATION}.page`)) === 'conversas')
}

async function dadosFixos() {
  await show(base({}))
  const sections = await textsOf(`${DIALOG}.querySelectorAll('h3')`)
  check('item sem critérios, atividade, perguntas, desdobramento e vínculos: essas seções não aparecem (nada fixo)', sameJson(sections, ['Detalhes', 'Plano', 'Mover para']), sections)
  const details = await textsOf(`${DIALOG}.querySelectorAll('dl dt, dl dd')`)
  check('Detalhes só traz o que o item tem (Tipo e Aberto por); sem prioridade nem estimativa inventadas', sameJson(details, ['Tipo', 'Tarefa', 'Aberto por', 'Kayke']), details)
  check('sem plano: "Este item ainda não tem plano" (texto do painel de plano)', (await sectionText('Plano')).includes('ainda não tem plano'), await sectionText('Plano'))
  await show(base({ state: 'triagem' }))
  check('em triagem: "Plano sai da triagem"', (await sectionText('Plano')).includes('Plano sai da triagem'))
  await show(base({ plan: 'Plano em lotes', priority: 'Alta', estimate: '2 h', activity: [{ id: 'a1', text: 'Criado', at: 'hoje' }], links: [{ id: 'l1', label: 'PR #1' }], description: 'Descrição real' }))
  const full = await textsOf(`${DIALOG}.querySelectorAll('h3')`)
  check('com os dados presentes, as seções Descrição, Atividade, Detalhes, Plano e Vínculos aparecem', ['Descrição', 'Atividade', 'Detalhes', 'Plano', 'Vínculos', 'Mover para'].every((title) => full.includes(title)), full)
  const details2 = await textsOf(`${DIALOG}.querySelectorAll('dl dt, dl dd')`)
  check('prioridade e estimativa do item aparecem nos Detalhes', details2.includes('Alta') && details2.includes('2 h'), details2)
  check('o texto do plano do item aparece na seção Plano', (await sectionText('Plano')).includes('Plano em lotes'))
  await show(base({ title: 'Título muito longo '.repeat(20) }))
  const overflow = await evaluate(`(() => { const d = ${DIALOG}; return { sw: d.scrollWidth, cw: d.clientWidth } })()`)
  check('título longo quebra linha e não gera rolagem horizontal no diálogo', overflow.sw <= overflow.cw, overflow)
}

async function main() {
  rmSync(join(OUT_DIR, 'checks.jsonl'), { force: true })
  await cdp.connect()
  try {
    await cdp.waitForAppMount()
    await pageRun(pageMountModal)
    for (const scenario of [criterio1e2, criterio3, criterio4, criterio5, criterio6, foco, estadosERodape, dadosFixos]) {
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
  kit.report()
}

main().catch((error) => {
  check('erro de execução', false, String(error.stack ?? error))
  process.exitCode = 1
})
