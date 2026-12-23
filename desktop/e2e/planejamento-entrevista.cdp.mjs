// E2E do modo planejamento como entrevista: rodada de perguntas no cartão, respostas juntas ao agente e aprovação do plano.
// Uso (via planejamento-entrevista-rodar.sh): node e2e/planejamento-entrevista.cdp.mjs <pre|run|report> entrevista
// App Tauri real, CLI falso em e2e/fake-claude: o roteiro do agente chama request_decision pelo servidor MCP real.
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { createCdp, selectBaseProject, sleep } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { fakeCli } from './fake-cli-comum.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-planejamento-entrevista'
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2e-planejamento-entrevista'
const POLL_MS = 200
const WAIT_MS = 30000
const IDLE_WAIT_MS = 60000
const VOKIA_EVENT = 'vokia://event'
const AGENT = 'axiom'
const PLANNING = 'planejamento'
const AUTO = 'auto'
const ROUND_TITLE = 'Escopo do bot'
const PLAN_TITLE = 'Plano do bot de RPG'
const EXTRA_MODULE = 'crafting também'
const DEADLINE = 'duas semanas'
const EXECUTING = 'Executando o plano aprovado.'
// Primeiras palavras da nota de entrevista (prompts.planningInterview em src-tauri/locales/pt-BR.json).
const INTERVIEW_NOTE = 'Modo planejamento ativo'
const ROUND = {
  kind: 'pergunta',
  title: ROUND_TITLE,
  questions: [
    { title: 'Qual plataforma?', options: ['Discord', 'Telegram'], recommended: 'Discord' },
    { title: 'Quais módulos?', options: ['Combate', 'Inventário', 'Loja'], multi: true },
    { title: 'Algum prazo?' },
  ],
}
const PLAN = { kind: 'plano', title: PLAN_TITLE, detail: 'Fase 1: combate e loja no Discord.' }

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-planejamento-entrevista.md',
  title: 'Modo planejamento · entrevista em rodadas e aprovação do plano',
  scriptName: 'planejamento-entrevista.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/planejamento-entrevista-rodar.sh',
})
const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const { evaluate, invoke, send, clickElement } = cdp
const fake = fakeCli(process.env.FAKE_CLAUDE_DIR ?? '')

function verify(name, passed, observed) {
  const text = JSON.stringify(observed)
  kit.check(`${name} → observado: ${text.length > 230 ? `${text.slice(0, 230)}…` : text}`, passed, observed)
}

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

async function screenshot(name) {
  const { data } = await send('Page.captureScreenshot', { format: 'png' })
  writeFileSync(join(OUT_DIR, `${name}.png`), Buffer.from(data, 'base64'))
}

const ROUND_JS = `document.querySelector('[data-testid="question-round"]')`
const chip = (label) => `[...${ROUND_JS}.querySelectorAll('button[aria-pressed]')].find((b) => b.textContent.trim() === ${JSON.stringify(label)})`
const button = (label) => `[...document.querySelectorAll('[data-testid="decision-panel"] button')].find((b) => b.textContent.trim() === ${JSON.stringify(label)})`
const pressed = () => evaluate(`[...${ROUND_JS}.querySelectorAll('button[aria-pressed="true"]')].map((b) => b.textContent.trim())`)
const progress = () => evaluate(`document.querySelector('[data-testid="question-round-progress"]')?.textContent.trim() ?? null`)
const key = async (keyName, code, virtualKey) => {
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key: keyName, code, windowsVirtualKeyCode: virtualKey, text: keyName.length === 1 ? keyName : undefined })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key: keyName, code, windowsVirtualKeyCode: virtualKey })
}
const typeInto = async (text) => {
  await clickElement(`document.querySelector('[data-testid="question-round-text"] input')`)
  await send('Input.insertText', { text })
}
const events = () => evaluate('window.__events ?? []')
const idle = () => waitUntilTrue(() => evaluate(`!['sending', 'thinking'].includes(${STORE('team')}.states.${AGENT})`), 'agente sem pedido em curso', IDLE_WAIT_MS)
const decisionTitled = (title) => waitUntilTrue(async () => (await events()).find((event) => event.type === 'decision' && event.title === title) ?? false, `decisão "${title}"`)
const mode = async (projectId) => (await invoke('get_execution_mode', { projectId })).ok

async function interview() {
  await evaluate(`window.addEventListener('error', (e) => (window.__errs ??= []).push(String(e.message))); window.addEventListener('unhandledrejection', (e) => (window.__errs ??= []).push(String(e.reason)))`)
  const project = await selectBaseProject(evaluate, { composer: false })
  await evaluate(`(() => { window.__events = []; const handler = window.__TAURI_INTERNALS__.transformCallback((e) => window.__events.push(e.payload)); return window.__TAURI_INTERNALS__.invoke('plugin:event|listen', { event: '${VOKIA_EVENT}', target: { kind: 'Any' }, handler }) })()`)
  await invoke('set_execution_mode', { projectId: project.id, mode: AUTO })
  await invoke('set_execution_mode', { projectId: project.id, mode: PLANNING })
  fake.reset({
    script: [
      `ferramentas ${JSON.stringify([['request_decision', ROUND]])}`,
      `ferramentas ${JSON.stringify([['request_decision', PLAN]])}`,
      EXECUTING,
    ],
  })

  const sent = await invoke('send_request', { to: AGENT, projectId: project.id, text: 'planeje um bot de RPG para Discord' })
  verify('preparo: send_request aceito', sent.err === undefined && sent.ok !== 'failed', sent)
  const round = await decisionTitled(ROUND_TITLE)
  verify('crit 1: a rodada chega ao app com as três perguntas, multi e recomendada', round.questions?.length === 3 && round.questions[1].multi === true && round.questions[0].recommended === 'Discord', round)
  const firstCall = fake.agentCalls()[0]
  verify('crit 1: em planejamento o agente recebe a instrução de entrevista', firstCall?.message?.includes(INTERVIEW_NOTE), firstCall?.message?.slice(-700))
  await idle()

  await evaluate(`${STORE('decisions')}.setOpen(true)`)
  await waitUntilTrue(() => evaluate(`Boolean(${ROUND_JS})`), 'cartão da rodada no painel')
  verify('crit 2: o cartão mostra a primeira pergunta e o progresso', (await progress()) === 'Pergunta 1 de 3', await progress())
  await screenshot('1-pergunta-unica')

  await clickElement(chip('Telegram'))
  await key('1', 'Digit1', 49)
  verify('crit 2: seleção única troca a opção e o atalho 1 escolhe a primeira', JSON.stringify(await pressed()) === '["Discord"]', await pressed())
  await key('Enter', 'Enter', 13)
  verify('crit 2: Enter avança para a pergunta 2', (await progress()) === 'Pergunta 2 de 3', await progress())

  await clickElement(chip('Combate'))
  await key('3', 'Digit3', 51)
  await typeInto(EXTRA_MODULE)
  verify('crit 3: seleção múltipla mantém as opções marcadas junto do texto livre', JSON.stringify(await pressed()) === '["Combate","Loja"]', await pressed())
  await screenshot('2-pergunta-multipla')
  await clickElement(`document.querySelector('[data-testid="question-round-advance"]')`)

  verify('crit 2: pergunta aberta sem opções aceita só texto', (await progress()) === 'Pergunta 3 de 3' && (await pressed()).length === 0, await progress())
  await typeInto(DEADLINE)
  await key('Enter', 'Enter', 13)
  const review = await waitUntilTrue(() => evaluate(`document.querySelector('[data-testid="question-round-review"]')?.innerText ?? null`), 'tela de revisão')
  verify('crit 4: a revisão lista as três respostas, com o texto livre somado à escolha', review.includes('Discord') && review.includes(`Combate, Loja, ${EXTRA_MODULE}`) && review.includes(DEADLINE), review)
  await screenshot('3-revisao')
  await key('Escape', 'Escape', 27)
  verify('crit 4: Escape volta da revisão para a última pergunta', (await progress()) === 'Pergunta 3 de 3', await progress())
  await key('Enter', 'Enter', 13)
  await clickElement(`document.querySelector('[data-testid="question-round-advance"]')`)

  await waitUntilTrue(async () => fake.agentCalls().length >= 2, 'agente acordado com as respostas da rodada')
  const answersCall = fake.agentCalls()[1].message
  verify('crit 5: o agente recebe as respostas da rodada juntas numa mensagem', ['Qual plataforma?', 'Discord', 'Combate, Loja', EXTRA_MODULE, DEADLINE].every((part) => answersCall.includes(part)), answersCall.slice(0, 900))
  const shownAsUser = (await events()).filter((event) => event.type === 'message' && event.from === 'user' && event.text?.includes(ROUND_TITLE))
  verify('crit 5: o JSON das respostas não aparece no chat como mensagem do usuário', shownAsUser.length === 0, shownAsUser)

  const plan = await decisionTitled(PLAN_TITLE)
  verify('crit 6: o plano vira cartão do tipo plano com as opções fixas do app', plan.kind === 'plano' && JSON.stringify(plan.options) === '["Aprovar plano","Ajustar"]', plan)
  await idle()
  await waitUntilTrue(() => evaluate(`Boolean(${button('Aprovar plano e executar')})`), 'botão de aprovar o plano')
  await screenshot('4-plano')
  verify('crit 6: ainda em planejamento antes da aprovação', (await mode(project.id)) === PLANNING, await mode(project.id))
  await clickElement(button('Aprovar plano e executar'))

  await waitUntilTrue(async () => fake.agentCalls().length >= 3, 'agente acordado para executar o plano')
  verify('crit 7: aprovar o plano devolve o projeto ao modo anterior (auto)', (await mode(project.id)) === AUTO, await mode(project.id))
  const executeCall = fake.agentCalls()[2].message
  verify('crit 7: o agente é acordado para executar, já sem a instrução de entrevista', executeCall.includes('aprovou') && !executeCall.includes(INTERVIEW_NOTE), executeCall.slice(0, 600))
  await idle()
  await screenshot('5-executando')
  verify('sem exceções não tratadas no WebView durante a fase', (await evaluate('window.__errs ?? []')).length === 0, await evaluate('window.__errs ?? []'))
}

async function runPhase() {
  await cdp.connect()
  try {
    await cdp.waitForAppMount()
    await interview().catch(async (error) => {
      await screenshot('falha')
      throw error
    })
  } finally {
    cdp.close()
  }
}

if (MODE === 'pre') kit.resetDataDir()
else if (MODE === 'run') await runPhase().catch((error) => kit.check('execução do roteiro', false, error.stack))
else if (MODE === 'report') kit.report()
