// E2E do item 107 (CLI ausente ou não logada). Uso (via cli-problema-rodar.sh):
//   node e2e/cli-problema.cdp.mjs <pre|run|report> <ausente|texto>
// App Tauri real. "ausente" sobe sem o codex no PATH, com um agente no Codex; "texto" sobe com HOME vazio, sem credenciais.
// O cartão vale para qualquer provedor usado por agentes: o texto muda só o nome, o comando e os detalhes vêm do provedor.
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { createCdp, selectBaseProject, sleep } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { fakeCli } from './fake-cli-comum.mjs'
import { STORE } from './store-acessor.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const CDP_PORT = process.env.PERSIST_CDP_PORT
const APP_URL_PREFIX = process.env.PERSIST_APP_URL
const DATA_DIR = process.env.PERSIST_DATA_DIR
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-cli-problema'
const FAKE_DIR = process.env.FAKE_CLAUDE_DIR
const IDENTIFIER = 'com.vokia.desktop.e2e-cli-problema'
const POLL_MS = 200
const WAIT_MS = 30000
const SETTLE_MS = 400
const CARD = '[data-testid="provider-problems-card"]'
const FAKE_HOME = process.env.PERSIST_FAKE_HOME
const CREDENTIALS_FILE = '.claude/.credentials.json'
const CODEX_AGENT = { name: 'Rex', role: 'Frontend Developer', avatar: 'ambar-rubi', cli: 'codex', model: 'gpt-5', command: 'codex' }

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-cli-problema.md',
  title: 'Item 107 · CLI ausente ou não logada',
  scriptName: 'cli-problema.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/cli-problema-rodar.sh',
})
const cdp = createCdp({ port: CDP_PORT, appUrlPrefix: APP_URL_PREFIX })
const { evaluate, invoke, send } = cdp
const fake = fakeCli(FAKE_DIR ?? '')

function verify(name, passed, observed) {
  const text = JSON.stringify(observed) ?? 'undefined'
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
  mkdirSync(OUT_DIR, { recursive: true })
  const shot = await send('Page.captureScreenshot', { format: 'png' })
  writeFileSync(join(OUT_DIR, `${name}.png`), Buffer.from(shot.data, 'base64'))
}

const readCard = () =>
  evaluate(`(() => {
    const node = document.querySelector('${CARD}')
    if (node === null) return null
    return {
      stillBroken: node.querySelector('[data-testid="provider-problems-still-broken"]') !== null,
      entries: [...node.querySelectorAll('article')].map((entry) => {
        const details = entry.querySelector('details')
        return {
          id: entry.dataset.testid.replace('provider-problem-', ''),
          title: entry.querySelector('[data-testid="provider-problem-title"]')?.innerText.trim(),
          command: entry.querySelector('pre')?.innerText.trim() ?? null,
          hasDetails: details !== null,
          detailsOpen: details?.open ?? null,
          detailText: entry.querySelector('[data-testid="provider-problem-details"]')?.textContent ?? '',
        }
      }),
    }
  })()`)
const clickRecheck = () =>
  evaluate(`[...document.querySelectorAll('${CARD} button')].find((item) => item.textContent.trim() === 'Verificar de novo').click()`)
const providerInfo = async (id) => (await invoke('list_providers')).ok.find((provider) => provider.id === id)

async function ausente() {
  const created = await invoke('create_agent', { draft: CODEX_AGENT })
  if (created.err !== undefined) throw new Error(`create_agent falhou: ${JSON.stringify(created.err)}`)
  await evaluate(`${STORE('roster')}.load()`)
  const codex = await providerInfo('codex')
  const card = await waitUntilTrue(readCard, 'cartão do provedor ausente')
  const [entry] = card.entries
  verify('provedor ausente que não é o Claude: o cartão usa o nome dele', card.entries.length === 1 && entry.id === 'codex' && entry.title === `${codex.label} não encontrado`, card.entries.map((item) => item.title))
  verify('provedor ausente: o cartão traz o comando de instalação do próprio provedor', entry.command === codex.installHint && codex.installHint.includes('codex'), entry.command)
  verify('provedor ausente: a saída técnica fica recolhida em "Ver detalhes"', entry.hasDetails && entry.detailsOpen === false, entry)
  await screenshot('cartao-ausente')
  await clickRecheck()
  const again = await waitUntilTrue(async () => ((await readCard())?.stillBroken ? readCard() : null), 'aviso de que ainda não está pronto')
  verify('provedor ausente: "Verificar de novo" sem instalar mantém o cartão e avisa', again.entries.length === 1 && again.stillBroken, again)
  const unused = (await invoke('list_providers')).ok.filter((provider) => provider.connectionStatus !== 'connected' && provider.id !== 'codex')
  verify('provedores que nenhum agente usa não entram no cartão', unused.every((provider) => !again.entries.some((item) => item.id === provider.id)), unused.map((provider) => provider.id))
}

async function texto() {
  const claude = await providerInfo('claude')
  const card = await waitUntilTrue(readCard, 'cartão de provedor não logado')
  const [entry] = card.entries
  verify('sem credenciais: o cartão diz que o provedor não está logado, com o nome dele', card.entries.length === 1 && entry.id === 'claude' && entry.title === `${claude.label} não logado`, card.entries.map((item) => item.title))
  verify('sem credenciais: o cartão traz o comando de login do provedor', entry.command === claude.connectHint, entry.command)
  verify('sem credenciais: a saída técnica fica só em "Ver detalhes", recolhida', entry.hasDetails && entry.detailsOpen === false && entry.detailText.length > 0, entry)
  await screenshot('cartao-nao-logado')

  const project = await selectBaseProject(evaluate)
  mkdirSync(join(FAKE_HOME, '.claude'), { recursive: true })
  writeFileSync(join(FAKE_HOME, CREDENTIALS_FILE), '{"login":"fake"}')
  await clickRecheck()
  const gone = await waitUntilTrue(async () => (await readCard()) === null, 'cartão some depois de logar')
  verify('depois de logar: "Verificar de novo" tira o cartão sem reiniciar o app', gone, await readCard())
  const remaining = (await invoke('cli_problem')).ok
  verify('depois de logar: cli_problem passa a devolver nada', remaining === null, remaining)
  await invoke('send_request', { to: 'axiom', projectId: project.id, text: 'responda ok', itemId: undefined })
  await waitUntilTrue(() => fake.agentCalls().length > 0, 'a CLI recebe o pedido depois da verificação')
  verify('depois de logar: um pedido chega ao agente pela CLI', fake.agentCalls().length > 0, fake.agentCalls().length)
}

const PHASES = { ausente, texto }

async function runPhase() {
  await cdp.connect()
  try {
    await cdp.waitForAppMount()
    await evaluate(`window.addEventListener('error', (e) => (window.__errs ??= []).push(String(e.message))); window.addEventListener('unhandledrejection', (e) => (window.__errs ??= []).push(String(e.reason)))`)
    await PHASES[PHASE]()
    await sleep(SETTLE_MS)
    verify('sem exceções não tratadas no WebView durante a fase', (await evaluate('window.__errs ?? []')).length === 0, await evaluate('window.__errs ?? []'))
  } finally {
    cdp.close()
  }
}

if (MODE === 'pre') {
  kit.resetDataDir()
} else if (MODE === 'run') await runPhase().catch((error) => kit.check('execução do roteiro', false, error.stack))
else if (MODE === 'report') kit.report()
