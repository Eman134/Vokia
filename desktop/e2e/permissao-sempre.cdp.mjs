// Permitir sempre (regra por projeto e comando), com CLI falsa e cartão real. Uso via permissao-sempre-rodar.sh:
// node e2e/permissao-sempre.cdp.mjs <pre|run|post|report|restore> <fase>
import { existsSync, mkdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { tmpdir } from 'node:os'
import { BASE_PROJECT_FOLDER, createCdp, selectBaseProject, sleep, waitUntil } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { createComposer } from './composer-comum.mjs'
import { createProject, switchProject } from './anexos-comum.mjs'
import { ask, cardCount, CARD, decide, decisionFor, NO_CARD_WAIT_MS, sendRequest } from './permissao-comum.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-permissao-sempre'
const DATA_DIR = process.env.PERSIST_DATA_DIR ?? ''
const SETTLE_MS = 400
const ALWAYS_BUTTON = 'Permitir sempre'
const APPROVE_BUTTON = 'Permitir'
const DENY_BUTTON = 'Negar'
const SEMPRE = 'git branch sempre-alvo'
const OUTRO = 'git branch sempre-outro'
const PROJECT_B = { name: 'Projeto sempre B E2E', folder: join(tmpdir(), 'vokia-e2e-projeto-sempre-b') }

const kit = createKit({
  identifier: process.env.IDENTIFIER ?? 'com.vokia.desktop.e2eapsempre',
  dataDir: DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-permissao-sempre.md',
  title: 'Permitir sempre (regra por projeto e comando)',
  scriptName: 'permissao-sempre.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/permissao-sempre-rodar.sh',
})
const { check } = kit

const alwaysButtonShown = (evaluate) =>
  evaluate(`[...document.querySelectorAll('${CARD} button')].some((item) => item.textContent.trim() === '${ALWAYS_BUTTON}')`)

// Quantas linhas de execução o comando já deixou no projeto (o fake escreve um arquivo por comando permitido).
const ranLines = (folder, command) => {
  const path = join(folder, `ran-${command.toLowerCase().replace(/[^a-z0-9]+/g, '_')}.txt`)
  return existsSync(path) ? readFileSync(path, 'utf8').split('\n').filter(Boolean).length : 0
}

async function run(cdp) {
  const { evaluate } = cdp
  const composer = createComposer(cdp)
  const projectA = await selectBaseProject(evaluate)
  await composer.installRequestLog()
  const projectB = await createProject(evaluate, PROJECT_B)
  await switchProject(evaluate, projectA)

  // Primeiro pedido do projeto A: o texto do pedido diz que "Permitir sempre" deveria aparecer já aqui.
  check('B0 primeiro pedido mostra o cartão', await ask(cdp, composer, 'git branch sempre-primeiro'))
  check('B0 "Permitir sempre" aparece no primeiro pedido, sem esperar 3 aprovações', await alwaysButtonShown(evaluate))
  await decide(cdp, { button: APPROVE_BUTTON })
  await composer.waitIdle()

  // Três aprovações distintas antes da sugestão atual (ALWAYS_SUGGESTION_MIN_APPROVALS = 3).
  for (const command of ['git branch sempre-a', 'git branch sempre-b', 'git branch sempre-c']) {
    await ask(cdp, composer, command)
    await decide(cdp, { button: APPROVE_BUTTON })
    await composer.waitIdle()
  }

  // B4: "Permitir sempre" no pedido alvo.
  check('B1 depois de 3 aprovações, "Permitir sempre" aparece no pedido alvo', await ask(cdp, composer, SEMPRE) && (await alwaysButtonShown(evaluate)))
  await decide(cdp, { button: ALWAYS_BUTTON })
  await composer.waitIdle()
  check('B1 a decisão do alvo foi allow', decisionFor(OUT_DIR, SEMPRE)?.behavior === 'allow', decisionFor(OUT_DIR, SEMPRE))

  // B5: o mesmo comando no mesmo projeto passa sem cartão.
  const beforeSame = ranLines(BASE_PROJECT_FOLDER, SEMPRE)
  await sendRequest(cdp, composer, SEMPRE)
  const cardSame = await waitUntil(async () => ((await cardCount(evaluate)) > 0 ? true : null), NO_CARD_WAIT_MS)
  await composer.waitIdle()
  check('B2 o mesmo comando no mesmo projeto passa sem cartão', cardSame === null && ranLines(BASE_PROJECT_FOLDER, SEMPRE) === beforeSame + 1, { cardSame, beforeSame, depois: ranLines(BASE_PROJECT_FOLDER, SEMPRE) })

  // B6: a regra está no banco, com o projeto e o comando.
  const rules = kit.readDb(`SELECT project_id, tool, command FROM permission_rules`)
  check('B3 a regra está em permission_rules com o projeto e o comando', rules.some((rule) => rule.project_id === projectA.id && rule.command === SEMPRE), rules)

  // B7: o mesmo comando em OUTRO projeto ainda pergunta.
  await switchProject(evaluate, projectB)
  check('B4 o mesmo comando em outro projeto ainda mostra cartão', await ask(cdp, composer, SEMPRE))
  await decide(cdp, { button: DENY_BUTTON })
  await composer.waitIdle()

  // B8: um comando diferente no mesmo projeto ainda pergunta.
  await switchProject(evaluate, projectA)
  check('B5 um comando diferente no mesmo projeto ainda mostra cartão', await ask(cdp, composer, OUTRO))
  await decide(cdp, { button: DENY_BUTTON })
  await composer.waitIdle()
  check('B5 a regra não cobriu o comando diferente', !kit.readDb(`SELECT command FROM permission_rules`).some((rule) => rule.command === OUTRO))
}

async function main() {
  if (MODE === 'report') return kit.report()
  if (MODE === 'restore' || MODE === 'post') return
  if (MODE === 'pre') {
    kit.resetDataDir()
    mkdirSync(join(OUT_DIR, 'fake'), { recursive: true })
    return
  }
  const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
  await cdp.connect()
  try {
    await cdp.waitForAppMount()
    await sleep(SETTLE_MS * 2)
    await run(cdp)
  } finally {
    cdp.close()
  }
}

main().catch((error) => {
  check(`erro de execução na fase ${PHASE}`, false, String(error.stack ?? error))
  process.exitCode = 1
})
