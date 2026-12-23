// E2E das conexões MCP. Uso (via mcp-conexoes-rodar.sh): node e2e/mcp-conexoes.cdp.mjs <pre|run|report> <fake>
// App Tauri real com CLI falso: catálogo na tela, conectar um servidor MCP falso (stdio) com consentimento, segredo no cofre,
// ajuste por projeto e entrega ao --mcp-config da CLI.
import { createCdp, selectBaseProject, sleep, waitUntil } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { existsSync, readFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { STORE } from './composer-comum.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const IDENTIFIER = process.env.IDENTIFIER ?? 'com.vokia.desktop.e2e-mcp-conexoes'
const WAIT_MS = 8000
const SECRET_VALUE = 'segredo-e2e-nao-vazar'
const SERVER_ID = 'servidor-falso'
const FAKE_SERVER_PATH = resolve('e2e/fake-mcp-server.mjs')
const CATALOG_COUNT_MIN = 10

const kit = createKit({
  identifier: IDENTIFIER,
  dataDir: process.env.PERSIST_DATA_DIR,
  outDir: process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-mcp-conexoes',
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-mcp-conexoes.md',
  title: 'Conexões MCP',
  scriptName: 'mcp-conexoes.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/mcp-conexoes-rodar.sh',
})
const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
const FAKE_LOG = join(process.env.FAKE_CLAUDE_DIR ?? '', 'fake-log.jsonl')
const readCalls = () => (existsSync(FAKE_LOG) ? readFileSync(FAKE_LOG, 'utf8').split('\n').filter((line) => line.trim()).map((line) => JSON.parse(line)) : [])
const { evaluate } = cdp

const verify = (name, passed, observed) => {
  const text = JSON.stringify(observed) ?? 'undefined'
  kit.check(`${name} → observado: ${text.length > 230 ? `${text.slice(0, 230)}…` : text}`, passed, observed)
}
const invoke = (command, args) =>
  evaluate(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(command)}, ${JSON.stringify(args ?? {})}).then((v) => ({ ok: v }), (e) => ({ err: String(e) }))`)
const call = async (command, args) => {
  const result = await invoke(command, args)
  if ('err' in result) throw new Error(`${command}: ${result.err}`)
  return result.ok
}
const until = (read) => waitUntil(async () => ((await read()) ? true : null), WAIT_MS).then((found) => found ?? false)
const click = (selector) => evaluate(`(() => { const el = document.querySelector(${JSON.stringify(selector)}); if (!el) return false; el.click(); return true })()`)
const exists = (selector) => evaluate(`Boolean(document.querySelector(${JSON.stringify(selector)}))`)

const connection = (extra = {}) => ({
  id: SERVER_ID,
  name: 'Servidor falso',
  catalogId: null,
  transport: 'stdio',
  url: null,
  command: 'node',
  args: [FAKE_SERVER_PATH],
  env: {},
  secretKeys: ['FAKE_API_KEY'],
  bearerKey: null,
  defaultEnabled: false,
  consentedAt: null,
  ...extra,
})

async function openSection() {
  await click('button[aria-label="Configurações"]')
  await waitUntil(() => evaluate(`Boolean(document.querySelector('nav button, [role="tablist"] button'))`), WAIT_MS)
  await evaluate(`[...document.querySelectorAll('button')].find((b) => b.textContent.trim() === 'Conexões MCP')?.click()`)
  return until(() => exists('[data-testid="mcp-section"]'))
}

async function run() {
  await cdp.connect()
  try {
    await cdp.waitForAppMount()
    const project = await selectBaseProject(evaluate)
    const listing = await call('list_agents')
    const roster = Array.isArray(listing) ? listing : (listing.agents ?? listing.profiles ?? [])
    const target = roster.find((entry) => (entry.id ?? entry.agent) === 'vexa') ?? roster.find((entry) => (entry.id ?? entry.agent) !== 'ember')
    const targetId = target.id ?? target.agent

    const catalog = await call('list_mcp_catalog')
    verify('catálogo traz os servidores conhecidos, sem repetir id', catalog.length >= CATALOG_COUNT_MIN && new Set(catalog.map((entry) => entry.id)).size === catalog.length, catalog.map((entry) => entry.id))
    verify('catálogo marca os que só têm OAuth como indisponíveis para conectar', catalog.filter((entry) => entry.oauthOnly).every((entry) => entry.secrets.length === 0), catalog.filter((entry) => entry.oauthOnly).map((entry) => entry.id))

    verify('a seção Conexões MCP abre pela página Configurações', await openSection(), null)
    verify('a tela mostra um cartão por servidor do catálogo', await until(() => evaluate(`document.querySelectorAll('[data-testid^="mcp-catalog-"]').length === ${catalog.length}`)), null)
    const overflow = await evaluate(`(() => { const nodes = [document.querySelector('[data-testid="mcp-section"]'), ...document.querySelectorAll('[data-testid="mcp-section"] *')]; return nodes.filter((n) => n.scrollWidth > n.clientWidth + 1 && getComputedStyle(n).overflowX === 'visible').map((n) => n.tagName + '.' + String(n.className).slice(0, 40)).slice(0, 5) })()`)
    verify('a seção não tem rolagem horizontal nem conteúdo vazando', overflow.length === 0, overflow)
    const icons = await evaluate(`document.querySelectorAll('[data-testid^="mcp-catalog-"] svg').length`)
    verify('cada cartão do catálogo tem um ícone', icons === catalog.length, icons)
    await evaluate(`(() => { const i = document.querySelector('[data-testid="mcp-search"]'); i.value = 'playwright'; i.dispatchEvent(new Event('input', { bubbles: true })) })()`)
    verify('a busca filtra o catálogo', await until(() => evaluate(`document.querySelectorAll('[data-testid^="mcp-catalog-"]').length === 1 && Boolean(document.querySelector('[data-testid="mcp-catalog-playwright"]'))`)), null)
    await evaluate(`(() => { const i = document.querySelector('[data-testid="mcp-search"]'); i.value = ''; i.dispatchEvent(new Event('input', { bubbles: true })) })()`)

    await click('[data-testid="mcp-connect-filesystem"]')
    verify('Conectar abre o diálogo com a pasta pedida e o comando exato', await until(() => exists('[data-testid="mcp-connect-dialog"]')) && (await exists('[data-testid="mcp-extra-arg"]')), null)
    const disabledWithoutConsent = await evaluate(`document.querySelector('[data-testid="mcp-submit"]').disabled`)
    verify('sem confirmar o comando o botão Conectar fica desabilitado', disabledWithoutConsent === true, disabledWithoutConsent)
    await evaluate(`document.querySelector('[data-testid="mcp-connect-dialog"]').dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))`)
    verify('Esc fecha o diálogo', await until(async () => !(await exists('[data-testid="mcp-connect-dialog"]'))), null)

    const refused = await invoke('save_mcp_connection', { connection: connection({ id: 'vokia' }), secrets: {}, consent: true })
    verify('id reservado (vokia) é recusado', 'err' in refused, refused)

    const tested = await call('test_mcp_connection', { connection: connection(), secrets: {} })
    verify('Testar abre o servidor falso e lista as ferramentas', tested.toolCount === 2 && tested.tools.includes('eco'), tested)

    const withoutConsent = await call('save_mcp_connection', { connection: connection(), secrets: { FAKE_API_KEY: SECRET_VALUE }, consent: false })
    verify('sem consentimento o servidor fica salvo mas pendente', withoutConsent.servers[0]?.consentedAt === null, withoutConsent.servers[0])
    const saved = await call('save_mcp_connection', { connection: connection({ defaultEnabled: false }), secrets: { FAKE_API_KEY: SECRET_VALUE }, consent: true })
    const server = saved.servers.find((item) => item.id === SERVER_ID)
    verify('com consentimento o servidor fica pronto e o segredo guardado aparece só como marcado', server?.consentedAt > 0 && server.secretsSaved.includes('FAKE_API_KEY'), server)
    const settingRaw = JSON.stringify(await call('get_settings'))
    verify('o valor do segredo não está no setting nem na listagem', !settingRaw.includes(SECRET_VALUE) && !JSON.stringify(saved).includes(SECRET_VALUE), null)

    const askAs = async (text) => {
      await call('send_request', { text, to: targetId, projectId: project.id, channelId: 0 })
      await sleep(1800)
      return readCalls().filter((entry) => entry.message?.includes(text)).at(-1)
    }
    const offByDefault = await askAs('mcp-padrao-desligado')
    verify('desligado por padrão, a CLI não recebe o servidor', offByDefault && !offByDefault.mcpServers.includes(SERVER_ID), offByDefault?.mcpServers)

    await call('set_mcp_project_enabled', { projectId: project.id, id: SERVER_ID, state: 'on' })
    const onInProject = await askAs('mcp-projeto-ligado')
    verify('ligado no projeto, o --mcp-config da CLI traz o servidor ao lado do vokia', onInProject?.mcpServers.includes(SERVER_ID) && onInProject.mcpServers.includes('vokia'), onInProject?.mcpServers)

    await call('set_mcp_project_enabled', { projectId: project.id, id: SERVER_ID, state: null })
    const inherited = await askAs('mcp-projeto-herda')
    verify('sem ajuste o projeto herda o padrão (desligado) de novo', inherited && !inherited.mcpServers.includes(SERVER_ID), inherited?.mcpServers)

    const imported = await call('import_mcp_json', { json: JSON.stringify({ mcpServers: { Outro: { command: 'npx', args: ['-y', 'pacote'], env: { API_KEY: 'x', MODO: 'y' } } } }) })
    verify('importar .mcp.json separa o segredo do que não é segredo', imported[0]?.connection.secretKeys.includes('API_KEY') && imported[0].connection.env.MODO === 'y', imported[0]?.connection)

    const removed = await call('remove_mcp_connection', { id: SERVER_ID })
    verify('remover tira o servidor e os ajustes dele', removed.servers.length === 0 || !removed.servers.some((item) => item.id === SERVER_ID), removed)
    const reopen = await call('list_mcp_connections')
    verify('depois de remover a listagem não guarda mais o segredo', !JSON.stringify(reopen).includes(SECRET_VALUE) && !(reopen.servers.some((item) => item.secretsSaved.length > 0)), reopen)

    const mcpStore = await evaluate(`typeof ${STORE('mcp-connections')}`)
    verify('a store de conexões existe', mcpStore === 'object', mcpStore)
  } finally {
    cdp.close()
  }
}

if (MODE === 'pre') kit.resetDataDir()
else if (MODE === 'run') {
  await run().catch((error) => kit.check('execução do roteiro', false, error.stack))
} else if (MODE === 'report') kit.report()
