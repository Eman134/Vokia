// Projeto git descartável para os E2E do workspace: commita `committed` e depois aplica `pending` como mudanças soltas.
import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { createInvoke, sleep, waitUntil } from './cdp-comum.mjs'

const GIT_IDENTITY = ['-c', 'user.name=E2E', '-c', 'user.email=e2e@example.invalid']
const PROJECT_ICON = 'folder'
const SELECT_TIMEOUT_MS = 10000
const SETTLE_MS = 500

function git(folder, ...args) {
  const result = spawnSync('git', args, { cwd: folder, encoding: 'utf8' })
  if (result.status !== 0) throw new Error(`git ${args.join(' ')} falhou: ${result.stderr}`)
}

function writeFiles(folder, files) {
  for (const [path, content] of Object.entries(files)) {
    mkdirSync(dirname(join(folder, path)), { recursive: true })
    writeFileSync(join(folder, path), content)
  }
}

export function createGitRepo(prefix, committed, pending = {}) {
  const folder = mkdtempSync(join(tmpdir(), prefix))
  writeFiles(folder, committed)
  git(folder, 'init', '-q')
  git(folder, ...GIT_IDENTITY, 'add', '.')
  git(folder, ...GIT_IDENTITY, 'commit', '-q', '-m', 'base')
  writeFiles(folder, pending)
  return folder
}

export async function selectFolderProject(evaluate, { name, folder, storeJs }) {
  const invoke = createInvoke(evaluate)
  const input = { name, symbol: PROJECT_ICON, description: '', origin: { kind: 'folder', path: folder } }
  const created = await invoke('create_project', { input })
  if (created.err !== undefined) throw new Error(`create_project falhou: ${JSON.stringify(created.err)}`)
  const selected = await invoke('select_project', { id: created.ok.id })
  if (selected.err !== undefined) throw new Error(`select_project falhou: ${JSON.stringify(selected.err)}`)
  const seen = await waitUntil(async () => {
    await evaluate(`${storeJs('projects')}.load()`)
    return evaluate(`${storeJs('projects')}.selected?.id === ${created.ok.id}`)
  }, SELECT_TIMEOUT_MS)
  if (!seen) throw new Error(`a store de projetos não selecionou o projeto ${name}`)
  await evaluate(`${storeJs('navigation')}.openConversation()`)
  await sleep(SETTLE_MS)
}
