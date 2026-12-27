// E2E dos presets de time. Uso (via presets-fluxo-rodar.sh): node e2e/presets-fluxo.cdp.mjs
// Um fluxo criado de um preset não pode tirar agentes dos fluxos que já existem.
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { waitUntil } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'

const LOAD_TIMEOUT_MS = 20000
const SETTLE_MS = 600
const BY_TESTID = (id) => `document.querySelector('[data-testid="${id}"]')`
const STORE = (name) => `document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('${name}')`
const DIALOG = `document.querySelector('[role="dialog"]')`

const run = createVisualRun({
  outDir: process.env.OUT_DIR,
  resultPath: 'e2e/RESULTADO-presets-fluxo.md',
  title: 'Presets de time na página de fluxos',
  scriptName: 'presets-fluxo.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/presets-fluxo-rodar.sh',
})
const { cdp, check, viewport, screenshot, sleep } = run
const { evaluate, clickElement } = cdp
const until = (js) => waitUntil(() => evaluate(js), LOAD_TIMEOUT_MS)

const invoke = (command, args) =>
  evaluate(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(command)}, ${JSON.stringify(args)})`)

async function snapshot(projectId) {
  const data = await invoke('get_orchestration')
  const members = (teamId) => data.placements.filter((p) => p.teamId === teamId).map((p) => p.agentId).sort()
  return { projectId, teams: data.teams.map((team) => ({ id: team.id, name: team.name, members: members(team.id) })) }
}

async function applyPreset(id, expectedFlows) {
  await clickElement(BY_TESTID(`team-preset-${id}`))
  await until(`${STORE('orchestration')}.snapshot.teams.length === ${expectedFlows}`)
  await sleep(SETTLE_MS)
}

const folder = mkdtempSync(join(tmpdir(), 'vokia-e2e-presets-'))
try {
  await cdp.connect()
  await cdp.waitForAppMount()
  await until(`!document.body.innerText.includes('Iniciando o Vokia')`)
  const project = await invoke('create_project', { input: { name: 'presets', symbol: 'folder', description: '', origin: { kind: 'folder', path: folder } } })
  await evaluate(`${STORE('projects')}.load().then(() => ${STORE('projects')}.select(${project.id}))`)
  await viewport(1440, 900)
  await evaluate(`${STORE('navigation')}.goTo('agentes')`)
  await until(`(${STORE('orchestration')}.snapshot?.teams.length ?? 0) === 1`)
  const before = await snapshot(project.id)

  // A página é carregada sob demanda: os dados chegam antes do botão.
  const newFlow = `[...document.querySelectorAll('button')].find((b) => b.textContent.trim() === 'Novo fluxo')`
  await until(`Boolean(${newFlow})`)
  await clickElement(newFlow)
  await until(`Boolean(${BY_TESTID('team-preset-dev')})`)
  check('Novo fluxo oferece os presets e o fluxo em branco', await evaluate(`${DIALOG}.querySelectorAll('[data-testid^="team-preset-"]').length === 6 && Boolean(${BY_TESTID('new-flow-blank')})`))
  await screenshot('novo-fluxo')

  await applyPreset('dev', 2)
  const after = await snapshot(project.id)
  const original = after.teams.find((team) => team.id === before.teams[0].id)
  check('o fluxo que já existia mantém os mesmos agentes', JSON.stringify(original.members) === JSON.stringify(before.teams[0].members), { before: before.teams, after: after.teams })
  const added = after.teams.find((team) => team.id !== original.id)
  check('o fluxo do preset nasce com o time dele', added.members.length === 4 && !added.members.some((agent) => original.members.includes(agent)), added)
  const roster = (await invoke('list_agents')).agents.filter((agent) => added.members.includes(agent.id))
  const tiers = Object.fromEntries(roster.map((agent) => [agent.role, agent.modelTier]))
  check('cada agente do preset nasce com o nível do papel dele', roster.length === 4 && tiers['Tech Lead'] === 'advanced' && tiers['Engenheiro de QA'] === 'intermediate' && Object.values(tiers).every(Boolean), tiers)
  check('o diálogo fecha depois de aplicar', await evaluate(`!${DIALOG}`))
  await screenshot('dois-fluxos')

  for (const team of after.teams) await invoke('delete_team', { id: team.id })
  await evaluate(`${STORE('orchestration')}.load()`)
  await until(`Boolean(${BY_TESTID('team-preset-design')})`)
  await screenshot('sem-fluxos')
  await applyPreset('design', 1)
  const fromEmpty = await snapshot(project.id)
  check('na tela vazia o preset também cria o fluxo', fromEmpty.teams[0].members.length === 4, fromEmpty.teams)
} finally {
  rmSync(folder, { recursive: true, force: true })
}

cdp.close()
process.exit(run.report())
