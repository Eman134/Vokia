// E2E do seletor de branch/worktree. Uso (via seletor-refs-rodar.sh): node e2e/seletor-refs.cdp.mjs
// App Tauri real, banco isolado e um repositório git alterado por fora do app enquanto ele roda.
import { execFileSync } from 'node:child_process'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { waitUntil } from './cdp-comum.mjs'
import { createVisualRun } from './frontend-visual-comum.mjs'
import { STORE } from './store-acessor.mjs'

const SETTLE_MS = 700
const WAIT_MS = 20000
const MAX_TOUR_STEPS = 8

const run = createVisualRun({
  outDir: process.env.OUT_DIR,
  resultPath: 'e2e/RESULTADO-seletor-refs.md',
  title: 'Seletor de branch/worktree acompanha o git',
  scriptName: 'seletor-refs.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/seletor-refs-rodar.sh',
})
const { cdp, check, viewport, screenshot, sleep } = run
const { evaluate, send, clickElement } = cdp

const root = mkdtempSync(join(tmpdir(), 'vokia-e2e-refs-'))
const repo = join(root, 'repo')
const linux = join(root, 'repo-wt-linux')
const git = (dir, ...args) => execFileSync('git', args, { cwd: dir, encoding: 'utf8' }).trim()

const TRIGGER = `document.querySelector('button[aria-haspopup="listbox"][aria-label^="Selecionar branch"], button[aria-haspopup="listbox"][aria-label^="Select branch"]')`
const PICKER = `${TRIGGER}?.parentElement`
const BUTTON = (text) => `[...${PICKER}.querySelectorAll('button')].find((button) => button.textContent.trim().startsWith(${JSON.stringify(text)}))`
const OPTION = (label, kind) =>
  `[...${PICKER}.querySelectorAll('[role=option]')].find((row) => row.innerText.replace(/\\s+/g, ' ').trim() === ${JSON.stringify(`${label} ${kind}`)})`

const until = (js) => waitUntil(() => evaluate(`Boolean(${js})`), WAIT_MS)
const label = () => evaluate(`${TRIGGER}?.innerText.trim() ?? null`)
const untilLabel = (expected) => until(`${TRIGGER}?.innerText.trim() === ${JSON.stringify(expected)}`)
const rows = () => evaluate(`[...(${PICKER}?.querySelectorAll('[role=option]') ?? [])].map((row) => row.innerText.replace(/\\s+/g, ' ').trim())`)
const focusWindow = () => evaluate(`window.dispatchEvent(new Event('focus'))`)

async function click(js) {
  await clickElement(js)
  await sleep(SETTLE_MS)
}

async function openPicker() {
  await click(TRIGGER)
}

async function closePicker() {
  await click(TRIGGER)
}

function prepareRepo() {
  execFileSync('git', ['init', '-b', 'develop', repo])
  git(repo, 'config', 'user.name', 'Teste')
  git(repo, 'config', 'user.email', 'teste@example.com')
  git(repo, 'config', 'commit.gpgsign', 'false')
  writeFileSync(join(repo, 'a.txt'), 'a\n')
  git(repo, 'add', '.')
  git(repo, 'commit', '-m', 'base')
  git(repo, 'branch', 'main')
}

async function openProject() {
  await evaluate(`${STORE('navigation')}.goTo('novo-projeto')`)
  if (!(await until(STORE('newProject')))) throw new Error('a tela de novo projeto não abriu')
  const error = await evaluate(`(async () => {
    const wizard = ${STORE('newProject')}
    wizard.originKind = 'folder'
    wizard.path = ${JSON.stringify(repo)}
    wizard.name = 'Refs'
    await wizard.create()
    return wizard.error?.message ?? null
  })()`)
  if (error !== null) throw new Error(`criar projeto falhou: ${error}`)
  for (let step = 0; step < MAX_TOUR_STEPS; step += 1) {
    const next = `document.querySelector('[data-testid="guided-tour-next"]')`
    if (!(await evaluate(`Boolean(${next})`))) break
    await click(next)
  }
  await evaluate(`${STORE('navigation')}.openConversation()`)
  if (!(await until(TRIGGER))) throw new Error('o seletor de branch não apareceu')
}

async function checkNewWorktreeAppears() {
  await openPicker()
  const before = await rows()
  await closePicker()
  git(repo, 'worktree', 'add', '-b', 'feat/linux-build', linux)
  await openPicker()
  await until(OPTION('feat/linux-build', 'worktree'))
  const after = await rows()
  check('worktree criado por fora aparece ao reabrir, uma única vez', after.filter((row) => row.startsWith('feat/linux-build ')).length === 1 && after.includes('feat/linux-build worktree'), { before, after })
  await screenshot('worktree-novo')
  await click(OPTION('feat/linux-build', 'worktree'))
  check('o worktree pode ser escolhido', (await label()) === 'feat/linux-build', await label())
}

async function checkRenameAndRemove() {
  git(linux, 'branch', '-m', 'feat/renamed')
  await focusWindow()
  await untilLabel('feat/renamed')
  check('renomear a branch atualiza o rótulo ao voltar o foco', (await label()) === 'feat/renamed', await label())
  git(repo, 'worktree', 'remove', linux)
  git(repo, 'branch', '-D', 'feat/renamed')
  await focusWindow()
  await untilLabel('develop')
  await openPicker()
  const after = await rows()
  check('remover o worktree devolve a escolha à branch atual e limpa a lista', (await label()) === 'develop' && !after.some((row) => row.includes('renamed')), { after })
  await closePicker()
}

async function checkCheckoutAndDetached() {
  git(repo, 'checkout', 'main')
  await focusWindow()
  await untilLabel('main')
  check('troca de branch no terminal aparece sem abrir o seletor', (await label()) === 'main', await label())
  git(repo, 'checkout', '--detach')
  const head = git(repo, 'rev-parse', 'HEAD').slice(0, 7)
  await openPicker()
  await untilLabel(head)
  const after = await rows()
  check('HEAD destacado mostra o commit como atual', (await label()) === head && after[0] === `${head} current` && after.includes('develop branch'), { after })
  await screenshot('head-destacado')
  await closePicker()
  git(repo, 'checkout', 'develop')
  await focusWindow()
  await untilLabel('develop')
}

async function checkCreateFromPicker() {
  await openPicker()
  await click(BUTTON('Novo worktree'))
  const input = `${PICKER}.querySelector('form input')`
  await evaluate(`(() => { const field = ${input}; field.value = 'feat/pelo-seletor'; field.dispatchEvent(new Event('input', { bubbles: true })) })()`)
  await click(`${PICKER}.querySelector('form button[type="submit"]')`)
  await until(`!${PICKER}.querySelector('form')`)
  await sleep(SETTLE_MS)
  await openPicker()
  const selected = await evaluate(`${PICKER}.querySelector('[aria-selected="true"]')?.innerText.replace(/\\s+/g, ' ').trim() ?? null`)
  check('worktree criado pelo seletor continua escolhido após recarregar', (await label()) === 'feat/pelo-seletor' && selected === 'feat/pelo-seletor worktree', { label: await label(), selected })
  await screenshot('criado-pelo-seletor')
  await closePicker()
}

async function checkChoosingBranchCreatesWorktree() {
  git(repo, 'branch', 'feat/sem-worktree')
  await openPicker()
  await until(OPTION('feat/sem-worktree', 'branch'))
  await click(OPTION('feat/sem-worktree', 'branch'))
  await untilLabel('feat/sem-worktree')
  const listed = git(repo, 'worktree', 'list')
  await openPicker()
  const selected = await evaluate(`${PICKER}.querySelector('[aria-selected="true"]')?.innerText.replace(/\\s+/g, ' ').trim() ?? null`)
  check('escolher uma branch sem worktree cria o worktree dela', listed.includes('[feat/sem-worktree]') && selected === 'feat/sem-worktree worktree', { listed, selected })
  await screenshot('branch-vira-worktree')
  await closePicker()
}

const FIELD = `document.querySelector('[data-testid="conversation-composer-field"]')`
const SEND = `document.querySelector('[data-testid="conversation-composer"] button[aria-label="Enviar"], [data-testid="conversation-composer"] button[aria-label="Send"]')`

// O envio é interceptado na janela: o roteiro confere o que sai da tela sem chamar a CLI de um provedor.
const captureSends = () => evaluate(`(() => {
  const real = window.fetch
  window.sentRequests = []
  window.fetch = (url, init) => {
    if (!String(url).endsWith('/send_request')) return real(url, init)
    window.sentRequests.push(JSON.parse(init.body))
    return Promise.resolve(new Response('"finished"', { headers: { 'Tauri-Response': 'ok', 'Content-Type': 'application/json' } }))
  }
  return true
})()`)

async function sendMessage(text) {
  const before = await evaluate('window.sentRequests.length')
  await evaluate(`(() => { const field = ${FIELD}; field.value = ${JSON.stringify(text)}; field.dispatchEvent(new Event('input', { bubbles: true })) })()`)
  await click(SEND)
  await until(`window.sentRequests.length > ${before}`)
  return evaluate('window.sentRequests.at(-1)?.worktreePath ?? null')
}

async function checkSendUsesWorktree() {
  if (!(await captureSends())) throw new Error('não foi possível interceptar o envio')
  await openPicker()
  await click(OPTION('feat/pelo-seletor', 'worktree'))
  const chosen = await sendMessage('rodar no worktree')
  check('o envio leva o worktree escolhido', typeof chosen === 'string' && chosen.includes('pelo-seletor'), { chosen })
  await evaluate(`${STORE('navigation')}.goTo('novo-projeto')`)
  await sleep(SETTLE_MS)
  await evaluate(`${STORE('navigation')}.openConversation()`)
  await until(TRIGGER)
  await untilLabel('feat/pelo-seletor')
  check('voltar à conversa mantém a escolha', (await label()) === 'feat/pelo-seletor', await label())
  await screenshot('envio-no-worktree')
  await openPicker()
  await click(OPTION('develop', 'current'))
  const current = await sendMessage('voltar à pasta do projeto')
  check('escolher a branch atual envia a volta à pasta padrão', current === '', { current })
}

prepareRepo()
await cdp.connect()
await send('Emulation.setFocusEmulationEnabled', { enabled: true })
await cdp.waitForAppMount()
await viewport(1440, 900)
try {
  await evaluate(`${STORE('userProfile')}.save('Kai', { icone: 'sol' })`)
  await evaluate(`${STORE('providers')}.dismissUpdatePopup()`)
  await openProject()
  for (const scenario of [checkNewWorktreeAppears, checkRenameAndRemove, checkCheckoutAndDetached, checkCreateFromPicker, checkChoosingBranchCreatesWorktree, checkSendUsesWorktree]) {
    await scenario()
  }
} catch (error) {
  check('o roteiro terminou sem exceção', false, String(error))
  await screenshot('falha')
}
const exitCode = run.report()
cdp.close()
rmSync(root, { recursive: true, force: true })
process.exit(exitCode)
