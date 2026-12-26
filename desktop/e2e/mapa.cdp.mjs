// E2E do Mapa do time sobre dados reais do banco (OR-8). Uso (via mapa-rodar.sh): node e2e/mapa.cdp.mjs <pre|run|report> <fake>
// App Tauri real com o CLI falso e banco novo. Nada de camada, time ou agente escrito aqui: tudo o que a tela mostra é
// comparado com o que o banco devolve (get_orchestration, list_agents, list_movements) e com as camadas e agentes que o próprio teste cria.
import { createCdp, sleep, waitUntil } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { fakeCli } from './fake-cli-comum.mjs'
import { BUTTON_BY_TEXT, DIALOG, createMapDialog } from './mapa-dialogo-comum.mjs'
import { STORE } from './store-acessor.mjs'
import { join } from 'node:path'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'

const [MODE, PHASE] = process.argv.slice(2)
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2emapa'
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-mapa'
const FAKE_DIR = process.env.FAKE_CLAUDE_DIR ?? join(OUT_DIR, 'fake')
const WIDTHS_PX = [900, 1024, 1280]
const VIEWPORT_HEIGHT_PX = 891
const UI_TIMEOUT_MS = 8000
const TURN_TIMEOUT_MS = 60000
const SETTLE_MS = 600
const MAP_SECTION = 'section[aria-label="Mapa"]'
const EMPTY_CELL_TEXT = 'Vincular'
const NO_LAYERS_TEXT = 'Nenhuma camada ainda.'
const NO_MOVEMENTS_TEXT = 'Nenhum movimento ainda.'
const NO_RULES_TEXT = 'Nenhuma seta ainda'
const UNPLACED_TITLE = 'Sem posição'
const ORCHESTRATION_TAB = 'Orquestração'
const TEAMS_TAB = 'Times e camadas'
const EDIT_IN_ORCHESTRATION = 'Editar na orquestração'
const CREATE_LABEL = 'Criar'
const NO_AGENTS_TEXT = 'sem agentes'
const WORK_SECONDS = 6
// Catálogo de avatares do app: cada agente precisa de um avatar que nenhum outro use.
const AVATAR_IDS = ['lume', 'ambar', 'vesper', 'quarzo', 'onix', 'selene', 'ambar-ouro', 'ambar-rubi', 'ambar-rosa', 'vesper-agua', 'onix-negro', 'selene-ouro', 'ember']

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-mapa.md',
  title: 'Mapa do time com dados reais (OR-8)',
  scriptName: 'mapa.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/mapa-rodar.sh fake',
})
const { check, resetDataDir } = kit
const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { evaluate, invoke, send, clickElement, waitForAppMount } = cdp
const dialog = createMapDialog(cdp)
const fake = fakeCli(FAKE_DIR)

const ok = async (command, args) => {
  const result = await invoke(command, args)
  if (result.err !== undefined) throw new Error(`${command} falhou: ${JSON.stringify(result.err)}`)
  return result.ok
}
const same = (left, right) => JSON.stringify(left) === JSON.stringify(right)
const waitFor = (expression, timeout = UI_TIMEOUT_MS) => waitUntil(async () => ((await evaluate(`Boolean(${expression})`)) ? true : null), timeout)
const TAB = (text) => `[...document.querySelectorAll('[role="tab"]')].find((tab) => tab.textContent.trim() === ${JSON.stringify(text)})`
const BUTTON = (text) => `[...document.querySelectorAll('button')].find((button) => button.textContent.trim() === ${JSON.stringify(text)})`

// Lê a matriz só do DOM: cabeçalhos de camada, linhas de time e, por célula, os cartões e o botão de célula vazia.
const readMatrix = (layerCount) =>
  evaluate(`(() => {
    const section = document.querySelector('${MAP_SECTION}')
    if (!section) return null
    const text = (node) => node.textContent.replace(/\\s+/g, ' ').trim()
    const cells = [...section.querySelector('.grid').children]
    const width = ${layerCount} + 1
    const cardOf = (card) => {
      const lines = [...card.querySelectorAll('span.truncate')].map(text)
      return { name: lines[0], line: lines[1] }
    }
    const header = cells.slice(1, width).map((cell) => [...cell.querySelectorAll('span')].map(text))
    const rows = []
    for (let start = width; start < cells.length; start += width) {
      const row = cells.slice(start, start + width)
      rows.push({
        team: [...row[0].querySelectorAll('span')].map(text),
        cells: row.slice(1).map((cell) => ({
          cards: [...cell.children].filter((child) => child.tagName !== 'BUTTON' && child.querySelector('svg')).map(cardOf),
          empty: [...cell.children].filter((child) => child.tagName === 'BUTTON').map(text),
        })),
      })
    }
    return { header, rows }
  })()`)

const pageText = () => evaluate(`document.body.innerText`)
const listText = (title) =>
  evaluate(`(() => {
    const heading = [...document.querySelectorAll('h2')].find((node) => node.textContent.trim() === ${JSON.stringify(title)})
    return heading ? [...heading.parentElement.querySelectorAll('li')].map((node) => node.textContent.replace(/\\s+/g, ' ').trim()) : null
  })()`)
const unplacedNames = () =>
  evaluate(`(() => {
    const heading = [...document.querySelectorAll('h2')].find((node) => node.textContent.trim() === ${JSON.stringify(UNPLACED_TITLE)})
    return heading ? [...heading.parentElement.querySelectorAll('li span.font-semibold')].map((node) => node.textContent.trim()) : []
  })()`)
const selectProject = async (id) => {
  await ok('select_project', { id })
  await evaluate(`${STORE('projects')}.load()`)
  await sleep(SETTLE_MS)
}

const RUN = {
  async fake() {
    await dialog.prepare()
    const projects = await ok('list_projects')
    const base = projects.find((project) => project.selected)
    const agents = (await ok('list_agents')).agents
    const nameOf = (id) => agents.find((agent) => agent.id === id)?.name
    await dialog.openMap()

    // 1) a matriz reflete o banco: camadas, times e cartões por célula
    const snapshot = await ok('get_orchestration', { projectId: base.id })
    await waitFor(`document.querySelector('${MAP_SECTION}')`)
    let matrix = await readMatrix(snapshot.layers.length)
    check('1: os cabeçalhos da matriz são as camadas do banco, na ordem e com a descrição', same(matrix.header.map((cell) => cell[0]), snapshot.layers.map((layer) => layer.name)) && same(matrix.header.map((cell) => cell[1]), snapshot.layers.map((layer) => layer.description)), matrix.header)
    check('1: as linhas são os times do banco, com a contagem de agentes posicionados', same(matrix.rows.map((row) => row.team[1]), snapshot.teams.map((team) => team.name)) && matrix.rows.every((row, index) => row.team[2].startsWith(String(snapshot.placements.filter((p) => p.teamId === snapshot.teams[index].id).length))), matrix.rows.map((row) => row.team))
    const expectedCells = snapshot.teams.map((team) => snapshot.layers.map((layer) => agents.filter((agent) => snapshot.placements.some((p) => p.agentId === agent.id && p.teamId === team.id && p.layerId === layer.id)).map((agent) => agent.name)))
    check('1: cada célula mostra exatamente os agentes posicionados nela (nome vindo do elenco real)', same(matrix.rows.map((row) => row.cells.map((cell) => cell.cards.map((card) => card.name))), expectedCells), matrix.rows.map((row) => row.cells.map((cell) => cell.cards.map((card) => card.name))))
    check('1: agente ocioso mostra "papel · estado" do elenco na segunda linha', matrix.rows.every((row) => row.cells.every((cell) => cell.cards.every((card) => card.line.startsWith(`${agents.find((agent) => agent.name === card.name).role} · `)))), matrix.rows.map((row) => row.cells.flatMap((cell) => cell.cards.map((card) => card.line))))
    const text = await pageText()
    check('1: sem movimentos ainda mostra "Nenhum movimento ainda." e, sem setas, o aviso do estado de regras', text.includes(NO_MOVEMENTS_TEXT) && text.includes(NO_RULES_TEXT))

    // 2) camada e time criados no banco aparecem na tela sem recarregar; time pelo diálogo real
    const layer = await ok('save_layer', { projectId: base.id, draft: { id: null, name: `Camada ${Date.now() % 100000}`, description: 'criada no teste', kind: 'pesquisar', instructions: '' } })
    const layerCount = snapshot.layers.length + 1
    const newColumn = await waitUntil(async () => {
      const read = await readMatrix(layerCount)
      return read?.header.at(-1)?.[0] === layer.name ? read : null
    }, UI_TIMEOUT_MS)
    check('2: camada criada pelo comando aparece como nova coluna ao fim, sem recarregar a página', newColumn !== null)
    const teamName = `Time ${Date.now() % 100000}`
    await dialog.openFrom(BUTTON_BY_TEXT('header', '+ Time'))
    await dialog.setField(0, teamName)
    await clickElement(BUTTON_BY_TEXT(DIALOG, CREATE_LABEL))
    const closed = await dialog.waitClosed()
    const afterTeam = await ok('get_orchestration', { projectId: base.id })
    const createdTeam = afterTeam.teams.find((team) => team.name === teamName)
    const newRow = await waitUntil(async () => (await readMatrix(layerCount))?.rows.find((row) => row.team[1] === teamName) ?? null, UI_TIMEOUT_MS)
    check('2: "+ Time" pelo diálogo grava no banco e a linha nova aparece "sem agentes" com todas as células vazias', closed && createdTeam !== undefined && newRow !== null && newRow.team[2] === NO_AGENTS_TEXT && newRow.cells.every((cell) => cell.cards.length === 0 && cell.empty[0] === EMPTY_CELL_TEXT), { createdTeam, newRow })

    // 3) agente novo no elenco fica em "Sem posição" e some de lá ao ser posicionado numa célula vazia
    const agentName = `Mapa${Date.now() % 100000}`
    const created = await evaluate(`${STORE('roster')}.create(${JSON.stringify({ name: agentName, role: agents[0].role, avatar: AVATAR_IDS.find((id) => !agents.some((agent) => agent.avatar === id)), cli: 'claude', model: 'haiku' })})`)
    const shown = await waitUntil(async () => ((await unplacedNames()).includes(agentName) ? true : null), UI_TIMEOUT_MS)
    check('3: agente criado no elenco aparece em "Sem posição" e não em nenhuma célula', shown === true && (await readMatrix(layerCount)).rows.every((row) => row.cells.every((cell) => cell.cards.every((card) => card.name !== agentName))))
    await ok('place_agent', { projectId: base.id, draft: { agentId: created.id, teamId: createdTeam.id, layerId: layer.id, instructions: '', maxInstances: 1 } })
    await waitUntil(async () => ((await unplacedNames()).includes(agentName) ? null : true), UI_TIMEOUT_MS)
    const placedRow = (await readMatrix(layerCount)).rows.find((row) => row.team[1] === teamName)
    check('3: posicionado, o agente sai de "Sem posição" e aparece na célula do time e da camada novos, com a contagem "1 agente"', !(await unplacedNames()).includes(agentName) && same(placedRow.cells.at(-1).cards.map((card) => card.name), [agentName]) && placedRow.team[2] === '1 agente', placedRow)

    // 4) estado real do agente na célula: muda enquanto trabalha e volta ao fim
    const leaderId = snapshot.settings.leaderAgent
    const leaderName = nameOf(leaderId)
    const peer = agents.find((agent) => agent.id !== leaderId)
    const readOpenMatrix = async () => {
      const read = await readMatrix(layerCount)
      if (read !== null) return read
      await dialog.openMap()
      return readMatrix(layerCount)
    }
    const leaderLine = async () => (await readOpenMatrix()).rows.flatMap((row) => row.cells.flatMap((cell) => cell.cards)).find((card) => card.name === leaderName)?.line
    const idleLine = await leaderLine()
    fake.reset({})
    await evaluate(`void ${STORE('team')}.send(${JSON.stringify(`trabalhe ${WORK_SECONDS}s`)}, ${JSON.stringify(leaderId)})`)
    const busy = await waitUntil(async () => ((await leaderLine()) !== idleLine ? true : null), TURN_TIMEOUT_MS)
    const leftMap = await evaluate(`${STORE('navigation')}.page ?? ${STORE('navigation')}.current ?? null`)
    check('4: enquanto o líder trabalha, o cartão dele muda o estado na segunda linha', busy === true, { idleLine, leftMap, state: await evaluate(`${STORE('feed')}.stateOf(${JSON.stringify(leaderId)})`) })
    const back = await waitUntil(async () => ((await leaderLine()) === idleLine ? true : null), TURN_TIMEOUT_MS)
    check('4: ao terminar, o cartão volta ao estado ocioso', back === true, await leaderLine())

    // 5) movimentos reais: a delegação do líder a outro agente do elenco aparece na lista com os nomes do elenco
    fake.reset({ script: [`Passo a ${peer.name}.\n@${peer.name}: faça isso`, 'Feito.', 'Obrigado.'] })
    await ok('send_request', { text: `peça a ${peer.name} o serviço`, to: leaderId, projectId: base.id, runId: null, itemId: null })
    const movement = await waitUntil(async () => {
      const lines = await listText('Movimentos')
      return lines !== null && lines.some((line) => line.startsWith(`${leaderName} `) && line.includes(peer.name)) ? lines : null
    }, TURN_TIMEOUT_MS)
    const stored = await ok('list_movements', { projectId: base.id })
    check('5: a passagem do líder ao agente aparece em "Movimentos" com os nomes do elenco e foi gravada em orch_handoffs', movement !== null && stored.some((move) => move.fromAgent === leaderId && move.toAgent === peer.id), { movement, stored: stored.length })
    check('5: "Nenhum movimento ainda." sai da tela quando há movimentos', !(await pageText()).includes(NO_MOVEMENTS_TEXT))
    await waitUntil(async () => ((await evaluate(`Object.values(${STORE('team')}.states).every((state) => state === 'idle')`)) ? true : null), TURN_TIMEOUT_MS)

    // 6) abas: "Orquestração" e o botão "Editar na orquestração"
    const tabs = () => evaluate(`[...document.querySelectorAll('[role="tab"]')].map((tab) => [tab.textContent.trim(), tab.getAttribute('aria-selected')])`)
    await clickElement(TAB(ORCHESTRATION_TAB))
    await sleep(SETTLE_MS)
    check('6: clicar em "Orquestração" seleciona a aba e esconde a matriz', same(await tabs(), [[TEAMS_TAB, 'false'], [ORCHESTRATION_TAB, 'true']]) && (await evaluate(`document.querySelector('${MAP_SECTION}') === null`)), await tabs())
    await clickElement(TAB(TEAMS_TAB))
    await waitFor(`document.querySelector('${MAP_SECTION}')`)
    await clickElement(BUTTON(EDIT_IN_ORCHESTRATION))
    await sleep(SETTLE_MS)
    check('6: "Editar na orquestração" leva à aba Orquestração', same((await tabs())[1], [ORCHESTRATION_TAB, 'true']), await tabs())
    await clickElement(TAB(TEAMS_TAB))
    await waitFor(`document.querySelector('${MAP_SECTION}')`)

    // 7) cada projeto tem o próprio mapa: o projeto novo traz só a semente e o de base volta com o que o teste criou
    const folder = mkdtempSync(join(tmpdir(), 'vokia-e2e-mapa-'))
    const other = await ok('create_project', { input: { name: `Outro ${Date.now() % 100000}`, symbol: 'folder', description: '', origin: { kind: 'folder', path: folder } } })
    await selectProject(other.id)
    const otherSnapshot = await ok('get_orchestration', { projectId: other.id })
    const otherShown = await waitUntil(async () => {
      const read = await readMatrix(otherSnapshot.layers.length)
      return read !== null && same(read.rows.map((row) => row.team[1]), otherSnapshot.teams.map((team) => team.name)) ? read : null
    }, UI_TIMEOUT_MS)
    check('7: no outro projeto o mapa mostra só as camadas e os times dele, sem o time nem a camada criados no projeto de base', otherShown !== null && !(await pageText()).includes(teamName) && !(await pageText()).includes(layer.name), otherSnapshot.layers.map((l) => l.name))
    await selectProject(base.id)
    const backToBase = await waitUntil(async () => ((await readMatrix(layerCount))?.rows.some((row) => row.team[1] === teamName) ? true : null), UI_TIMEOUT_MS)
    check('7: voltar ao projeto de base mostra de novo a camada e o time criados nele', backToBase === true && (await readMatrix(layerCount)).header.at(-1)[0] === layer.name)

    // 8) a página não rola na horizontal em larguras comuns
    for (const width of WIDTHS_PX) {
      await send('Emulation.setDeviceMetricsOverride', { width, height: VIEWPORT_HEIGHT_PX, deviceScaleFactor: 1, mobile: false })
      await sleep(SETTLE_MS)
      const overflow = await evaluate(`document.documentElement.scrollWidth - document.documentElement.clientWidth`)
      check(`8: sem rolagem horizontal da página em ${width}px`, overflow <= 0, overflow)
    }
    await send('Emulation.clearDeviceMetricsOverride')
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

if (MODE === 'pre') resetDataDir()
else if (MODE === 'run') await runPhase().catch((error) => check('execução do roteiro', false, error.stack))
else if (MODE === 'report') kit.report()
