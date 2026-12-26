// E2E da Etapa SD-2 (backlog real na tela). Uso (via backlog-pagina-rodar.sh): node e2e/backlog-pagina.cdp.mjs <pre|run|post|report> <fase>
// Fases: vazio (banco vazio, carga, troca de projeto, filtro, erro de list_backlog), semeia (grava itens e fecha o app),
// reabre (itens sobrevivem ao reinício, item com error vindo do banco, mover/critério persistem).
// Itens semeados por invoke('save_backlog_item'): nenhum caminho de UI cria item até a SD-3.
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { DatabaseSync } from 'node:sqlite'
import { createCdp, sleep } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const CDP_PORT = process.env.PERSIST_CDP_PORT
const APP_URL_PREFIX = process.env.PERSIST_APP_URL
const DATA_DIR = process.env.PERSIST_DATA_DIR
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-backlog-real'
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2e-sd2'
const POLL_MS = 250
const SETTLE_MS = 400
const WAIT_MS = 15000
const PROJECT_SYMBOL = 'folder'
const FIXTURE_FILE = join(OUT_DIR, 'fixture.json')
const RAIL_LABEL = 'Backlog e planos'
const SAMPLE_LABEL = 'dados de exemplo'
const EMPTY_COLUMN_TEXT = 'Nada aqui'
const LOADING_TEXT = 'Carregando o backlog…'
const EMPTY_BOARD_TITLE = 'Nenhum item neste projeto.'
const EMPTY_BOARD_TEXT = 'Quando um pedido virar item, ele aparece aqui.'
const LOAD_ERROR_PREFIX = 'Não foi possível carregar o backlog: '
const SAMPLE_IDS = ['FRT-1', 'ADM-02', 'WEB-24', 'PAY-14', 'PIX-6', 'PIX-7', 'CHK-09', 'PIX-2', 'CHK-05']
const SAMPLE_FEATURES = ['Pix', 'Painel', 'Checkout', 'Cartão']
const COLUMN_NAMES = ['Backlog', 'Ready', 'In progress', 'In review', 'Done']
const ALL_LABEL = 'Todas'
const BROKEN_ID = 'QUE-1'
const BROKEN_JSON = '{não é json'
const GRID = `document.querySelector('[role="list"][aria-label="Colunas do backlog"]')`
const COLUMN = (name) => `document.querySelector('section[aria-label="${name}"]')`

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-backlog-real.md',
  title: 'Etapa SD-2 · Backlog real na tela',
  scriptName: 'backlog-pagina.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/backlog-pagina-rodar.sh',
})
const { check, resetDataDir } = kit

const cdp = createCdp({ port: CDP_PORT, appUrlPrefix: APP_URL_PREFIX })
const { evaluate, invoke, clickElement, waitForAppMount } = cdp

const item = (id, extra = {}) => ({
  id,
  title: `Título ${id}`,
  type: 'task',
  state: 'vazio',
  tags: [],
  who: 'voce',
  by: 'Kayke',
  origin: 'usuario',
  questions: [],
  micro: [],
  criteria: [],
  activity: [],
  links: [],
  ...extra,
})

async function waitUntilTrue(read, description, timeoutMs = WAIT_MS) {
  const deadline = Date.now() + timeoutMs
  let last
  while (Date.now() < deadline) {
    last = await read()
    if (last) return last
    await sleep(POLL_MS)
  }
  throw new Error(`tempo esgotado: ${description} | último=${JSON.stringify(last)}`)
}

const goTo = (page) => evaluate(`${STORE('navigation')}.goTo(${JSON.stringify(page)})`)
const reloadProjects = () => evaluate(`${STORE('projects')}.load()`)

async function selectProject(id) {
  const selected = await invoke('select_project', { id })
  if (selected.err !== undefined) throw new Error(`select_project falhou: ${JSON.stringify(selected)}`)
  await reloadProjects()
}

async function addProject(name, folder) {
  const created = await invoke('create_project', { input: { name, symbol: PROJECT_SYMBOL, description: '', origin: { kind: 'folder', path: folder } } })
  if (created.ok === undefined) throw new Error(`create_project falhou: ${JSON.stringify(created)}`)
  return created.ok
}

async function seed(projectId, items) {
  for (const entry of items) {
    const saved = await invoke('save_backlog_item', { projectId, item: entry })
    if (saved.err !== undefined) throw new Error(`save_backlog_item(${entry.id}) falhou: ${JSON.stringify(saved.err)}`)
  }
}

// Recarrega a página do backlog pela store, como a troca de projeto faz.
const reloadBacklog = (projectId) => evaluate(`${STORE('backlog')}.load(${projectId})`)

const columnCards = (name) => evaluate(`[...${COLUMN(name)}.querySelectorAll('article')].map((a) => a.querySelector('header span')?.textContent.trim())`)
const columnTexts = (name) => evaluate(`${COLUMN(name)}.innerText`)
const allCards = async () => (await Promise.all(COLUMN_NAMES.map(columnCards))).flat()
const pageText = () => evaluate('document.body.innerText')
const featureButtons = () => evaluate(`[...document.querySelectorAll('[role="group"][aria-label="Feature"] button')].map((b) => b.textContent.trim())`)
const featureDisabled = () => evaluate(`document.querySelector('[role="group"][aria-label="Feature"]')?.getAttribute('aria-disabled')`)
const summaryText = () => evaluate(`[...document.querySelectorAll('span.ml-auto')].map((s) => s.textContent.trim()).find((t) => t.includes('itens ·')) ?? null`)
const emptyBoardShown = () => evaluate(`document.body.innerText.includes(${JSON.stringify(EMPTY_BOARD_TITLE)})`)
const loadErrorShown = () => evaluate(`document.body.innerText.includes(${JSON.stringify(LOAD_ERROR_PREFIX)})`)
const isBusy = () => evaluate(`${GRID}.getAttribute('aria-busy')`)
const cardLabel = (id) => `[...document.querySelectorAll('article')].find((a) => a.querySelector('header span')?.textContent.trim() === ${JSON.stringify(id)})`

async function openBacklog() {
  await goTo('backlog')
  await waitUntilTrue(() => evaluate(`Boolean(${GRID})`), 'página do backlog montada')
}

async function clickFeature(label) {
  await clickElement(`[...document.querySelectorAll('[role="group"][aria-label="Feature"] button')].find((b) => b.textContent.trim() === ${JSON.stringify(label)})`)
  await sleep(SETTLE_MS)
}

const PRE = { vazio: resetDataDir, semeia: resetDataDir, reabre: () => {} }

const RUN = {
  async vazio() {
    const rootA = mkdtempSync(join(tmpdir(), 'vokia-e2e-sd2-a-'))
    const rootB = mkdtempSync(join(tmpdir(), 'vokia-e2e-sd2-b-'))
    try {
      await evaluate(`window.addEventListener('error', (e) => (window.__errs ??= []).push(String(e.message))); window.addEventListener('unhandledrejection', (e) => (window.__errs ??= []).push(String(e.reason)))`)
      const projectA = await addProject('Projeto SD2 A', rootA)
      const projectB = await addProject('Projeto SD2 B', rootB)
      await selectProject(projectA.id)

      // crit 1: banco vazio
      await openBacklog()
      await waitUntilTrue(emptyBoardShown, 'UiEmpty do quadro vazio')
      check('crit 1: projeto novo mostra o quadro vazio (UiEmpty com título e texto)', (await pageText()).includes(EMPTY_BOARD_TITLE) && (await pageText()).includes(EMPTY_BOARD_TEXT), (await pageText()).slice(0, 400))
      check('crit 1: nenhum rótulo "dados de exemplo"', !(await pageText()).toLowerCase().includes(SAMPLE_LABEL), await pageText())
      check('crit 1: nenhum cartão no quadro vazio', (await allCards()).length === 0, await allCards())
      const bodyText = await pageText()
      check('crit 1: nenhum id de exemplo no texto da página', SAMPLE_IDS.every((id) => !bodyText.includes(id)), SAMPLE_IDS.filter((id) => bodyText.includes(id)))
      check('crit 1: as cinco colunas existem, todas com "Nada aqui" e contador 0', (await Promise.all(COLUMN_NAMES.map(async (name) => (await columnTexts(name)).includes(EMPTY_COLUMN_TEXT)))).every(Boolean), await Promise.all(COLUMN_NAMES.map(columnTexts)))
      check('crit 1: resumo zerado', (await summaryText()) === '0 itens · 0 em triagem · 0 não triados · 0 propostas esperando você · 0 em revisão', await summaryText())
      check('crit 1: nome do projeto no cabeçalho, sem sufixo de exemplo', bodyText.includes('Projeto SD2 A'), bodyText.slice(0, 200))
      check('crit 4: filtro de feature vazio só tem "Todas"', JSON.stringify(await featureButtons()) === JSON.stringify([ALL_LABEL]), await featureButtons())
      check('crit 4: nenhuma feature de exemplo (Pix/Painel/Checkout/Cartão) no filtro', SAMPLE_FEATURES.every((feature) => !bodyText.includes(feature)), SAMPLE_FEATURES.filter((feature) => bodyText.includes(feature)))
      check('crit 4: filtro de feature ativo (não desabilitado)', (await featureDisabled()) !== 'true', await featureDisabled())

      // Itens do projeto A: features com caixa diferente, sem feature, coluna Ready/Done, vários.
      await seed(projectA.id, [
        item('A-1', { title: 'Item pix', feature: 'pix', column: 'Backlog' }),
        item('A-2', { title: 'Item Pix caixa alta', feature: 'Pix', column: 'Ready' }),
        item('A-3', { title: 'Item checkout', feature: 'checkout', column: 'Done' }),
        item('A-4', { title: 'Item sem feature', column: 'Backlog' }),
        item('A-5', { title: 'Item ácido', feature: 'Ácido', state: 'triagem' }),
      ])
      await seed(projectB.id, [item('B-1', { title: 'Só do B', feature: 'Beta', column: 'Ready' })])
      await reloadBacklog(projectA.id)
      await waitUntilTrue(async () => (await allCards()).length === 5, 'cinco cartões do projeto A')
      check('crit 2: item gravado aparece na coluna certa (Backlog, Ready, Done)', JSON.stringify([await columnCards('Backlog'), await columnCards('Ready'), await columnCards('Done')]) === JSON.stringify([['A-1', 'A-4', 'A-5'], ['A-2'], ['A-3']]), [await columnCards('Backlog'), await columnCards('Ready'), await columnCards('Done')])
      check('crit 2: o quadro deixa de mostrar o vazio com itens carregados', !(await emptyBoardShown()), await pageText())
      check('crit 2: resumo conta os cinco itens (1 em triagem, 4 não triados)', (await summaryText()) === '5 itens · 1 em triagem · 4 não triados · 0 propostas esperando você · 0 em revisão', await summaryText())

      // crit 4: filtro com itens reais, ordem pt-BR, caixa diferente conta como valores distintos.
      check('crit 4: opções = Todas + features distintas ordenadas pt-BR (caixa diferente = valores distintos)', JSON.stringify(await featureButtons()) === JSON.stringify([ALL_LABEL, ...['pix', 'Pix', 'checkout', 'Ácido'].sort((a, b) => a.localeCompare(b, 'pt-BR'))]), await featureButtons())
      await clickFeature('pix')
      check('crit 4: filtrar "pix" mostra só A-1 (A-2 tem "Pix" com outra caixa)', JSON.stringify(await allCards()) === JSON.stringify(['A-1']), await allCards())
      check('crit 4: o filtro não altera o resumo (totais do projeto)', (await summaryText()) === '5 itens · 1 em triagem · 4 não triados · 0 propostas esperando você · 0 em revisão', await summaryText())
      await clickFeature('Pix')
      check('crit 4: filtrar "Pix" mostra só A-2', JSON.stringify(await allCards()) === JSON.stringify(['A-2']), await allCards())
      await clickFeature('Ácido')
      check('crit 4: feature com acento filtra o item certo', JSON.stringify(await allCards()) === JSON.stringify(['A-5']), await allCards())
      await clickFeature(ALL_LABEL)
      check('crit 4: "Todas" mostra todos, inclusive o item sem feature', (await allCards()).length === 5 && (await allCards()).includes('A-4'), await allCards())

      // Feature que some: escolhida, depois o único item dela é apagado do filtro por troca de projeto.
      await clickFeature('Ácido')
      await selectProject(projectB.id)
      await waitUntilTrue(async () => JSON.stringify(await allCards()) === JSON.stringify(['B-1']), 'backlog do projeto B')
      check('crit 5: trocar de projeto mostra só o backlog do outro (B-1), nunca o do anterior', JSON.stringify(await allCards()) === JSON.stringify(['B-1']), await allCards())
      check('feature que some: o filtro voltou a "Todas" e o item B-1 aparece', JSON.stringify(await featureButtons()) === JSON.stringify([ALL_LABEL, 'Beta']) && (await allCards()).includes('B-1'), await featureButtons())
      check('feature que some: o botão "Todas" está pressionado', (await evaluate(`document.querySelector('[role="group"][aria-label="Feature"] button[aria-pressed="true"]')?.textContent.trim()`)) === ALL_LABEL)

      // Troca de projeto durante a carga: resposta antiga descartada, loadError herdado limpo.
      const staleCheck = await evaluate(`(async () => {
        const backlog = ${STORE('backlog')}
        const first = backlog.load(${projectA.id})
        const second = backlog.load(${projectB.id})
        const results = await Promise.all([first, second])
        return { results, ids: backlog.items.map((entry) => entry.id), loading: backlog.loading, loaded: backlog.loadedProjectId }
      })()`)
      check('crit 5: carga antiga (A) iniciada e substituída pela nova (B) é descartada', staleCheck.results[0] === false && staleCheck.results[1] === true && JSON.stringify(staleCheck.ids) === JSON.stringify(['B-1']) && staleCheck.loading === false, staleCheck)
      const reverse = await evaluate(`(async () => {
        const backlog = ${STORE('backlog')}
        const first = backlog.load(${projectB.id})
        const second = backlog.load(${projectA.id})
        await Promise.all([first, second])
        return { ids: backlog.items.map((entry) => entry.id).sort(), loading: backlog.loading, loaded: backlog.loadedProjectId }
      })()`)
      check('crit 5: ordem inversa (B depois A) termina com o backlog de A', JSON.stringify(reverse.ids) === JSON.stringify(['A-1', 'A-2', 'A-3', 'A-4', 'A-5']) && reverse.loading === false, reverse)

      // Troca pela UI em sequência rápida (A→B→A→B): termina em B, sem itens de A.
      await selectProject(projectA.id)
      await selectProject(projectB.id)
      await selectProject(projectA.id)
      await selectProject(projectB.id)
      await waitUntilTrue(async () => JSON.stringify(await allCards()) === JSON.stringify(['B-1']), 'troca rápida termina em B')
      check('crit 5: troca rápida A→B→A→B termina com o backlog de B', JSON.stringify(await allCards()) === JSON.stringify(['B-1']) && (await isBusy()) === 'false', { cards: await allCards(), busy: await isBusy() })

      // Estado carregando: aria-busy e "Carregando o backlog…" enquanto a resposta não chega.
      const loadingProbe = await evaluate(`(async () => {
        const backlog = ${STORE('backlog')}
        const pending = backlog.load(${projectA.id})
        await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)))
        const probe = { busy: document.querySelector('[role="list"][aria-label="Colunas do backlog"]').getAttribute('aria-busy'), text: document.body.innerText.includes(${JSON.stringify(LOADING_TEXT)}), empty: document.body.innerText.includes(${JSON.stringify(EMPTY_BOARD_TITLE)}), loading: backlog.loading }
        await pending
        return probe
      })()`)
      check('estado carregando: se a carga ainda está pendente, mostra "Carregando o backlog…" e nunca o vazio', loadingProbe.loading ? loadingProbe.text && !loadingProbe.empty && loadingProbe.busy === 'true' : !loadingProbe.empty, loadingProbe)

      // erro de list_backlog: projeto que não existe mais.
      const ghost = await evaluate(`(async () => {
        const backlog = ${STORE('backlog')}
        const ok = await backlog.load(999999)
        await new Promise((resolve) => setTimeout(resolve, 300))
        return { ok, loading: backlog.loading, loadError: backlog.loadError, items: backlog.items.length, feedErrors: ${STORE('team')}.feed.filter((e) => e.type === 'error').map((e) => e.message) }
      })()`)
      check('erro de list_backlog: load devolve false, não deixa em "Carregando" e guarda o motivo', ghost.ok === false && ghost.loading === false && typeof ghost.loadError === 'string' && ghost.loadError.includes('999999') && ghost.items === 0, ghost)
      check('erro de list_backlog: o aviso também vai para o feed (comportamento existente)', ghost.feedErrors.some((message) => message.includes('999999')), ghost.feedErrors)
      check('erro de list_backlog: a tela mostra o aviso com o prefixo e o motivo', (await loadErrorShown()) && (await pageText()).includes('999999'), (await pageText()).slice(0, 400))
      check('erro de list_backlog: sem UiEmpty de quadro vazio e colunas com "Nada aqui"', !(await emptyBoardShown()) && (await columnTexts('Backlog')).includes(EMPTY_COLUMN_TEXT) && (await isBusy()) === 'false', { empty: await emptyBoardShown(), busy: await isBusy() })
      await reloadBacklog(projectA.id)
      await waitUntilTrue(async () => (await allCards()).length === 5, 'recarga bem-sucedida depois do erro')
      check('erro herdado: a carga seguinte bem-sucedida limpa o aviso de erro', !(await loadErrorShown()) && (await evaluate(`${STORE('backlog')}.loadError`)) === null, await pageText())
      // Troca de projeto limpa o erro herdado (watch da página, não só a store).
      await evaluate(`${STORE('backlog')}.load(999999)`)
      await waitUntilTrue(loadErrorShown, 'aviso de erro visível')
      await selectProject(projectA.id)
      await waitUntilTrue(async () => !(await loadErrorShown()) && (await allCards()).length === 5, 'troca de projeto limpa o erro')
      check('erro herdado: trocar de projeto (B→A) limpa o aviso e mostra o backlog do novo projeto', !(await loadErrorShown()), await pageText())

      // Aviso fechado: o botão Fechar some com o aviso; trocar de projeto e falhar de novo mostra de novo.
      await evaluate(`${STORE('backlog')}.load(999999)`)
      await waitUntilTrue(loadErrorShown, 'aviso de erro visível (2)')
      await clickElement(`[...document.querySelectorAll('button[aria-label="Fechar"]')].at(-1)`)
      await sleep(SETTLE_MS)
      check('aviso de erro: Fechar esconde o aviso, e a tela segue sem "Carregando"', !(await loadErrorShown()) && (await isBusy()) === 'false', await pageText())
      await selectProject(projectB.id)
      await evaluate(`${STORE('backlog')}.load(999999)`)
      await waitUntilTrue(loadErrorShown, 'aviso reaparece depois de trocar de projeto')
      check('aviso de erro: nova falha depois de trocar de projeto volta a mostrar o aviso', await loadErrorShown())

      // crit 3: ações da store (moveTo, addTags, toggleCriterion) gravam; recarregar do banco confirma.
      await selectProject(projectA.id)
      await waitUntilTrue(async () => (await allCards()).length === 5, 'projeto A recarregado')
      await evaluate(`(() => { const backlog = ${STORE('backlog')}; backlog.moveTo('A-4', 'Ready'); backlog.moveTo('A-4', 'Done'); backlog.addTags('A-1', ['bug']) })()`)
      await sleep(SETTLE_MS * 2)
      await reloadBacklog(projectA.id)
      await waitUntilTrue(async () => (await allCards()).length === 5, 'recarga depois de mover')
      check('crit 3: duas ações seguidas no mesmo item (Ready e Done) terminam em Done depois de recarregar', (await columnCards('Done')).includes('A-4') && !(await columnCards('Ready')).includes('A-4'), { done: await columnCards('Done'), ready: await columnCards('Ready') })
      check('crit 3: etiqueta gravada persiste', (await evaluate(`JSON.parse(JSON.stringify(${STORE('backlog')}.items.find((entry) => entry.id === 'A-1').tags))`)).includes('bug'))
      const invalidMove = await invoke('move_backlog_item', { projectId: projectA.id, id: 'A-4', column: 'In progress' })
      check('mover para coluna não permitida (In progress) é recusado e A-4 não sai de Done', invalidMove.err !== undefined && (await columnCards('Done')).includes('A-4'), invalidMove)

      check('sem exceções não tratadas no WebView durante a fase', ((await evaluate('window.__errs ?? []')).length) === 0, await evaluate('window.__errs ?? []'))
    } finally {
      rmSync(rootA, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 })
      rmSync(rootB, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 })
    }
  },

  async semeia() {
    const root = mkdtempSync(join(tmpdir(), 'vokia-e2e-sd2-persist-'))
    writeFileSync(FIXTURE_FILE, JSON.stringify({ root }))
    const project = await addProject('Projeto SD2 persistência', root)
    await selectProject(project.id)
    await seed(project.id, [
      item('P-1', { title: 'Mover e persistir', feature: 'Persistência', column: 'Backlog' }),
      item('P-2', { title: 'Critério e etiqueta', feature: 'Persistência', tags: ['bug'], criteria: [{ id: 'c1', text: 'Critério um', done: false }], questions: [{ id: 'q1', text: 'Qual?', options: ['a', 'b'] }] }),
      item(BROKEN_ID, { title: 'Vai quebrar no banco', feature: 'Persistência' }),
      item('P-3', { title: 'Item normal depois do quebrado', feature: 'Outra' }),
    ])
    await openBacklog()
    await waitUntilTrue(async () => (await allCards()).length === 4, 'quatro cartões semeados')
    check('semeia: quatro itens gravados aparecem na coluna Backlog', JSON.stringify(await columnCards('Backlog')) === JSON.stringify(['P-1', 'P-2', BROKEN_ID, 'P-3']), await columnCards('Backlog'))
    await evaluate(`(() => {
      const backlog = ${STORE('backlog')}
      backlog.moveTo('P-1', 'Ready')
      backlog.moveTo('P-1', 'Done')
      backlog.addTags('P-2', ['urgente'])
      backlog.toggleCriterion('P-2', 'c1')
      backlog.answer('P-2', 'q1', 'b')
    })()`)
    await sleep(SETTLE_MS * 3)
    check('semeia: P-1 foi para Done na tela depois de duas ações seguidas', (await columnCards('Done')).includes('P-1'), await columnCards('Done'))
  },

  async reabre() {
    const list = (await invoke('list_projects')).ok
    const project = list.find((entry) => entry.name === 'Projeto SD2 persistência')
    await selectProject(project.id)
    await openBacklog()
    await waitUntilTrue(async () => (await allCards()).length === 4, 'itens depois de reabrir o app')
    check('crit 2: os itens gravados sobrevivem a reiniciar o app', (await allCards()).sort().join() === ['P-1', 'P-2', BROKEN_ID, 'P-3'].sort().join(), await allCards())
    check('crit 3: P-1 movido para Done persiste depois de reiniciar', (await columnCards('Done')).includes('P-1'), await columnCards('Done'))
    const p2 = await evaluate(`JSON.parse(JSON.stringify(${STORE('backlog')}.items.find((entry) => entry.id === 'P-2')))`)
    check('crit 3: etiqueta, critério e resposta de triagem persistem depois de reiniciar', (p2?.tags ?? []).includes('urgente') && (p2?.tags ?? []).includes('bug') && p2?.criteria?.[0]?.done === true && p2?.questions?.[0]?.selected === 'b', p2)
    const broken = await evaluate(`${cardLabel(BROKEN_ID)}?.innerText ?? null`)
    check('crit 6: o item com dado inválido aparece como erro no card', broken !== null && broken.includes('Erro ao ler este item:'), broken)
    const storeBroken = await evaluate(`JSON.parse(JSON.stringify(${STORE('backlog')}.items.find((entry) => entry.id === ${JSON.stringify(BROKEN_ID)})?.error ?? null))`)
    check('crit 6: a store recebe o item com error.reason preenchido', storeBroken !== null && typeof storeBroken.reason === 'string' && storeBroken.reason.length > 0, storeBroken)
    check('crit 6: a página não travou (sem aviso de carga, sem "Carregando")', !(await loadErrorShown()) && (await isBusy()) === 'false', await pageText())
    const normals = await Promise.all(['P-1', 'P-2', 'P-3'].map((id) => evaluate(`${cardLabel(id)}?.innerText ?? ''`)))
    check('crit 6: os demais itens aparecem normais, sem texto de erro', normals.every((text) => text !== '' && !text.includes('Erro ao ler')), normals)
    await clickElement(cardLabel(BROKEN_ID)).catch(() => {})
    await sleep(SETTLE_MS)
    check('crit 6: clicar no item com erro não abre o modal nem muda a store', (await evaluate(`${STORE('backlog')}.openId`)) === null && (await evaluate(`Boolean(document.querySelector('[role="dialog"]'))`)) === false, await evaluate(`${STORE('backlog')}.openId`))
    await clickElement(cardLabel('P-1')).catch(() => {})
    await sleep(SETTLE_MS)
    check('crit 6: um item normal abre o modal', (await evaluate(`${STORE('backlog')}.openId`)) === 'P-1', await evaluate(`${STORE('backlog')}.openId`))
  },
}

const POST = {
  vazio: () => {},
  semeia() {
    const db = new DatabaseSync(kit.dbPath)
    try {
      db.exec(`UPDATE backlog_items SET tasks = '${BROKEN_JSON}' WHERE id = '${BROKEN_ID}'`)
      const row = db.prepare('SELECT tasks FROM backlog_items WHERE id = ?').get(BROKEN_ID)
      check('semeia (preparo): linha QUE-1 adulterada no banco com JSON inválido', row.tasks === BROKEN_JSON, row)
    } finally {
      db.close()
    }
  },
  reabre() {
    const root = existsSync(FIXTURE_FILE) ? JSON.parse(readFileSync(FIXTURE_FILE, 'utf8')).root : null
    if (root) rmSync(root, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 })
  },
}

async function runPhase() {
  await cdp.connect()
  try {
    await waitForAppMount()
    await RUN[PHASE]()
  } finally {
    cdp.close()
  }
}

if (MODE === 'pre') PRE[PHASE]?.()
else if (MODE === 'post') POST[PHASE]?.()
else if (MODE === 'run') await runPhase().catch((error) => check('execução do roteiro', false, error.stack))
else if (MODE === 'report') kit.report()
