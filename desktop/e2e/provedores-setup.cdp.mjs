// E2E dos diálogos de configuração de provedores. Uso (via provedores-setup-rodar.sh): node e2e/provedores-setup.cdp.mjs
// App Tauri real e banco isolado: o provedor criado aqui é uma CLI inexistente, então o teste falha e o cadastro segue por "salvar assim mesmo".
import { createInvoke, selectBaseProject, waitUntil } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'

const OUT_DIR = process.env.OUT_DIR
const SETTLE_MS = 500
const TEST_TIMEOUT_MS = 20000
const PROVIDER_ID = 'e2e-fantasma'
const PROVIDER_LABEL = 'CLI Fantasma E2E'
const NEW_BASIC_MODEL = 'modelo-basico-e2e'
const GLOBALS_JS = `document.querySelector('#app').__vue_app__.config.globalProperties`
const I18N_JS = `${GLOBALS_JS}.$i18n`
const T_JS = `${GLOBALS_JS}.$t`
const PROVIDERS_JS = `${GLOBALS_JS}.$pinia._s.get('providers')`
const DIALOG = (id) => `document.querySelector('[data-testid=${id}]')`
const LIST_ITEM = (id) => `${DIALOG('provider-setup-dialog')}?.querySelector('[data-provider-id=${JSON.stringify(id)}]')`

const run = createVisualRun({
  outDir: OUT_DIR,
  resultPath: 'e2e/RESULTADO-provedores-setup.md',
  title: 'Provedores · lista, cadastro, edição, remoção e idioma',
  scriptName: 'provedores-setup.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/provedores-setup-rodar.sh',
})
const { cdp, check, info, viewport, screenshot, sleep } = run
const { evaluate, send, clickElement } = cdp
const invoke = createInvoke(evaluate)

const translate = (key, params = {}) => evaluate(`${T_JS}(${JSON.stringify(key)}, ${JSON.stringify(params)})`)
const exists = (js) => evaluate(`Boolean(${js})`)
const focusedInside = (dialogId) => evaluate(`Boolean(${DIALOG(dialogId)}?.contains(document.activeElement))`)
const buttonIn = (scope, text) => `[...(${scope}?.querySelectorAll('button') ?? [])].find((b) => b.textContent.trim() === ${JSON.stringify(text)})`

async function pressEscape() {
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27 })
  await sleep(SETTLE_MS)
}

async function setValue(js, value) {
  await evaluate(`(() => { const el = ${js}; el.value = ${JSON.stringify(value)}; el.dispatchEvent(new Event('input', { bubbles: true })) })()`)
  await sleep(SETTLE_MS / 2)
}

// A lista recarrega ao abrir (descoberta das CLIs); só depois dela o diálogo mostra linhas ou cai no cadastro.
async function openSetup(target) {
  await evaluate(`${PROVIDERS_JS}.openSetup(${target === undefined ? '' : JSON.stringify(target)})`)
  await sleep(SETTLE_MS)
  await waitUntil(() => evaluate(`!${PROVIDERS_JS}.loading`), TEST_TIMEOUT_MS)
  await sleep(SETTLE_MS)
}

async function checkListOpens() {
  await evaluate(`document.body.focus()`)
  await openSetup()
  check('abrir mostra a lista de provedores com o foco dentro do diálogo', (await exists(DIALOG('provider-setup-dialog'))) && (await focusedInside('provider-setup-dialog')))
  const rows = await evaluate(`${DIALOG('provider-setup-dialog')}.querySelectorAll('[data-provider-id]').length`)
  const transport = await evaluate(`${DIALOG('provider-setup-dialog')}.querySelector('[data-testid=provider-tool-transport]')?.textContent.trim() ?? null`)
  check('a lista traz os provedores e o transporte traduzido', rows > 0 && Boolean(transport), { rows, transport })
  await screenshot('provedores-lista')
}

async function addProviderByJson() {
  await clickElement(DIALOG('setup-new-provider'))
  await sleep(SETTLE_MS)
  check('"novo provedor" troca a lista pelo cadastro', (await exists(DIALOG('provider-add-dialog'))) && !(await exists(DIALOG('provider-setup-dialog'))))
  await setValue(DIALOG('setup-json-input'), '{"id": "sem-comando"}')
  await clickElement(DIALOG('setup-apply-json'))
  await sleep(SETTLE_MS)
  const missing = await evaluate(`${DIALOG('provider-add-dialog')}.querySelector('[role=alert]')?.textContent.trim() ?? null`)
  check('JSON sem id ou comando mostra o aviso traduzido', missing === (await translate('providers.setup.invalidJsonMissing')), missing)
  const config = { id: PROVIDER_ID, label: PROVIDER_LABEL, protocol: 'generic-cli', defaultCommand: 'vokia-cli-inexistente-e2e', tiers: { basic: 'b1', intermediate: 'i1', advanced: 'a1' } }
  await setValue(DIALOG('setup-json-input'), JSON.stringify(config))
  await clickElement(DIALOG('setup-apply-json'))
  await sleep(SETTLE_MS)
  const fields = await evaluate(`[...${DIALOG('provider-add-dialog')}.querySelectorAll('input:not([type=checkbox])')].map((i) => i.value)`)
  check('aplicar o JSON preenche id, nome, comando e faixas', fields.includes(PROVIDER_ID) && fields.includes(PROVIDER_LABEL) && fields.includes('i1'), fields)
  await clickElement(DIALOG('setup-test-save-btn'))
  const tested = await waitUntil(() => exists(DIALOG('provider-test-result')), TEST_TIMEOUT_MS)
  const resultText = await evaluate(`${DIALOG('provider-test-result')}?.textContent.trim() ?? null`)
  check('testar a CLI inexistente falha e mostra o motivo', tested && (await evaluate(`${DIALOG('provider-test-result')}.className.includes('text-danger')`)), resultText)
  await screenshot('provedores-cadastro-falhou')
  await clickElement(buttonIn(DIALOG('provider-add-dialog'), await translate('providers.setup.saveAnyway')))
  await waitUntil(() => evaluate(`${PROVIDERS_JS}.providers.some((p) => p.id === ${JSON.stringify(PROVIDER_ID)})`), TEST_TIMEOUT_MS)
  await sleep(SETTLE_MS)
  check('"salvar assim mesmo" grava e volta para a lista com o provedor novo', (await exists(LIST_ITEM(PROVIDER_ID))) && !(await exists(DIALOG('provider-add-dialog'))))
}

async function editTiers() {
  await clickElement(`${LIST_ITEM(PROVIDER_ID)}.querySelectorAll('button')[1]`)
  await sleep(SETTLE_MS)
  const title = await evaluate(`${DIALOG('provider-edit-dialog')}?.querySelector('h2')?.textContent.trim() ?? null`)
  check('editar abre o diálogo com o nome do provedor e o foco dentro', title === (await translate('providers.setup.editTitle', { label: PROVIDER_LABEL })) && (await focusedInside('provider-edit-dialog')), title)
  await pressEscape()
  check('Esc na edição volta para a lista', !(await exists(DIALOG('provider-edit-dialog'))) && (await exists(DIALOG('provider-setup-dialog'))))
  await clickElement(`${LIST_ITEM(PROVIDER_ID)}.querySelectorAll('button')[1]`)
  await sleep(SETTLE_MS)
  await setValue(`${DIALOG('provider-edit-dialog')}.querySelector('[data-tier=basic] input, input[data-tier=basic]') ?? ${DIALOG('provider-edit-dialog')}.querySelector('input')`, NEW_BASIC_MODEL)
  await clickElement(DIALOG('provider-edit-save'))
  await sleep(SETTLE_MS)
  const askedToApply = await exists(DIALOG('provider-apply-tiers-dialog'))
  info('confirmação das faixas', { askedToApply })
  check('trocar a faixa com agentes no elenco pergunta se eles seguem o novo modelo', askedToApply)
  await pressEscape()
  check('Esc fecha só a pergunta e mantém a edição aberta', !(await exists(DIALOG('provider-apply-tiers-dialog'))) && (await exists(DIALOG('provider-edit-dialog'))))
  await clickElement(DIALOG('provider-edit-save'))
  await sleep(SETTLE_MS)
  await clickElement(buttonIn(DIALOG('provider-apply-tiers-dialog'), await translate('providers.setup.applyTiersNo')))
  await waitUntil(() => evaluate(`${PROVIDERS_JS}.providers.find((p) => p.id === ${JSON.stringify(PROVIDER_ID)})?.tiers.basic === ${JSON.stringify(NEW_BASIC_MODEL)}`), TEST_TIMEOUT_MS)
  const saved = await invoke('list_providers')
  const stored = (saved.ok ?? []).find?.((p) => (p.config ?? p).id === PROVIDER_ID)
  info('provedor salvo', stored ?? saved)
  check('"só o provedor" grava a faixa nova e volta para a lista', (await evaluate(`${PROVIDERS_JS}.providers.find((p) => p.id === ${JSON.stringify(PROVIDER_ID)})?.tiers.basic`)) === NEW_BASIC_MODEL && (await exists(DIALOG('provider-setup-dialog'))))
}

async function openDirect() {
  await pressEscape()
  check('Esc na lista fecha a configuração', !(await exists(DIALOG('provider-setup-dialog'))))
  await openSetup(PROVIDER_LABEL.toUpperCase())
  check('abrir direto pelo nome (sem diferenciar maiúsculas) cai na edição sem a lista', (await exists(DIALOG('provider-edit-dialog'))) && !(await exists(DIALOG('provider-setup-dialog'))))
  await pressEscape()
  check('fechar a edição aberta direto fecha tudo', !(await evaluate(`${PROVIDERS_JS}.setupOpen`)))
  await openSetup('cli-que-nao-existe-e2e')
  const prefilled = await evaluate(`[...(${DIALOG('provider-add-dialog')}?.querySelectorAll('input') ?? [])].map((i) => i.value)`)
  check('nome desconhecido abre o cadastro já preenchido', prefilled.includes('cli-que-nao-existe-e2e'), prefilled)
  await pressEscape()
}

async function removeProvider() {
  await openSetup()
  await clickElement(`${LIST_ITEM(PROVIDER_ID)}.querySelectorAll('button')[2]`)
  await sleep(SETTLE_MS)
  check('remover pede confirmação com o nome do provedor', (await evaluate(`${DIALOG('provider-remove-dialog')}?.querySelector('h2')?.textContent ?? ''`)).includes(PROVIDER_LABEL))
  await evaluate(`${I18N_JS}.locale = 'en-US'`)
  await sleep(SETTLE_MS)
  const cancel = await evaluate(`${DIALOG('provider-remove-dialog')}?.querySelectorAll('button')[0]?.textContent.trim() ?? null`)
  check('a confirmação troca de idioma aberta', cancel === (await translate('common.cancel')) && cancel !== null, cancel)
  await evaluate(`${I18N_JS}.locale = 'pt-BR'`)
  await sleep(SETTLE_MS)
  await clickElement(buttonIn(DIALOG('provider-remove-dialog'), await translate('providers.remove')))
  await waitUntil(() => evaluate(`!${PROVIDERS_JS}.providers.some((p) => p.id === ${JSON.stringify(PROVIDER_ID)})`), TEST_TIMEOUT_MS)
  await sleep(SETTLE_MS)
  check('confirmar remove o provedor e volta para a lista', !(await exists(LIST_ITEM(PROVIDER_ID))) && (await exists(DIALOG('provider-setup-dialog'))))
  await pressEscape()
}

await cdp.connect()
await cdp.waitForAppMount()
await viewport(1440, 960)
await evaluate(`window.__errs = []; window.addEventListener('error', (e) => window.__errs.push(String(e.message))); window.addEventListener('unhandledrejection', (e) => window.__errs.push(String(e.reason)))`)
await selectBaseProject(evaluate, { composer: false })
await waitUntil(() => evaluate(`${GLOBALS_JS}.$pinia._s.get('roster')?.load?.().then(() => true)`), TEST_TIMEOUT_MS)

await checkListOpens()
await addProviderByJson()
await editTiers()
await openDirect()
await removeProvider()

const errors = await evaluate('window.__errs')
check('sem exceções não tratadas no WebView', errors.length === 0, errors)

cdp.close()
process.exit(run.report())
