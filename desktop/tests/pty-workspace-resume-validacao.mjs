// Garante que ao reabrir o workspace de terminais do Vokia:
// 1. Sessões pendentes salvas são carregadas e retomadas ao abrir o workspace (por clique ou auto-open);
// 2. O badge `totalCount` contabiliza sessões pendentes antes de restaurar;
// 3. `kill` remove a sessão e fecha o workspace quando era a última;
// 4. `resumeSession` atualiza o painel encerrado no mesmo slot.
// Execução: cd desktop && node --import ./tests/setup-locale.mjs --test tests/pty-workspace-resume-validacao.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createJiti } from 'jiti'

const calls = []
const listeners = new Map()

let workspaceSnapshot = {
  state: {
    workspaceOpen: false,
    dockMode: true,
    layoutMode: 'columns',
    focusedId: 'pty-2',
    zoomedId: null,
  },
  sessions: [],
  pendingSessions: [
    {
      id: 'pty-1',
      position: 0,
      providerId: 'claude',
      model: 'opus',
      cwd: 'C:/Vokia',
      title: 'claude --model opus',
      liveTitle: 'Auth fix',
      cliSessionId: 'aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa',
      cols: 120,
      rows: 32,
      createdAt: 100,
      updatedAt: 200,
    },
    {
      id: 'pty-2',
      position: 1,
      providerId: 'codex',
      model: 'gpt-6-luna',
      cwd: 'C:/Vokia',
      title: 'codex -m gpt-6-luna',
      cliSessionId: 'bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb',
      cols: 120,
      rows: 32,
      createdAt: 150,
      updatedAt: 210,
    },
  ],
}

let restoredSessions = [
  {
    id: 'pty-1',
    providerId: 'claude',
    providerLabel: 'Claude Code',
    model: 'opus',
    command: 'claude --model opus --resume aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa',
    title: 'claude --model opus',
    liveTitle: 'Auth fix',
    cwd: 'C:/Vokia',
    cols: 120,
    rows: 32,
    pid: 1001,
    alive: true,
    exitCode: null,
    createdAt: 100,
    cliSessionId: 'aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa',
    resumed: true,
    resumable: true,
  },
  {
    id: 'pty-2',
    providerId: 'codex',
    providerLabel: 'Codex',
    model: 'gpt-6-luna',
    command: 'codex resume -m gpt-6-luna bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb',
    title: 'codex -m gpt-6-luna',
    cwd: 'C:/Vokia',
    cols: 120,
    rows: 32,
    pid: 1002,
    alive: true,
    exitCode: null,
    createdAt: 150,
    cliSessionId: 'bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb',
    resumed: true,
    resumable: true,
  },
]

function handle(command, args) {
  switch (command) {
    case 'plugin:event|listen': {
      listeners.set(args.event, args.handler)
      return 1
    }
    case 'plugin:event|unlisten':
      return null
    case 'pty_load_workspace':
      return workspaceSnapshot
    case 'pty_restore_workspace':
      return { sessions: restoredSessions, errors: [] }
    case 'pty_resume': {
      const target = restoredSessions.find((s) => s.id === args.id)
      return { ...target, alive: true, exitCode: null, resumed: true }
    }
    case 'pty_save_workspace_state':
      return { ...workspaceSnapshot.state, ...args.state }
    case 'pty_kill':
      return null
    default:
      return null
  }
}

globalThis.window = globalThis
globalThis.__TAURI_INTERNALS__ = {
  invoke: async (command, args) => {
    calls.push({ command, args })
    return handle(command, args)
  },
  transformCallback: () => 0,
  unregisterCallback: () => {},
}
globalThis.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} }

const jiti = createJiti(import.meta.url)
const { createPinia, setActivePinia } = jiti('pinia')

test('reabrir o workspace minimizado após reinício retoma todas as sessões salvas com resume', async () => {
  calls.length = 0
  setActivePinia(createPinia())
  const { usePtyTerminals } = jiti('../src/features/terminal/usePtyTerminals.ts')
  const pty = usePtyTerminals()

  await pty.start()
  await pty.setAppReady(true)

  // Workspace estava minimizado: não abre sozinho, mas preserva layout e badge.
  assert.equal(pty.workspaceOpen, false)
  assert.equal(pty.dockMode, true)
  assert.equal(pty.layoutMode, 'columns')
  assert.equal(pty.totalCount, 2)
  assert.equal(calls.filter((c) => c.command === 'pty_restore_workspace').length, 0)

  // Usuário clica no botão Terminais / Ctrl+` -> abre o workspace e retoma as sessões.
  pty.toggleWorkspace()
  await new Promise((r) => setTimeout(r, 20))

  assert.equal(pty.workspaceOpen, true)
  assert.equal(pty.paletteOpen, false)
  assert.equal(calls.filter((c) => c.command === 'pty_restore_workspace').length, 1)
  assert.equal(pty.sessions.length, 2)
  assert.equal(pty.pendingSessions.length, 0)
  assert.equal(pty.sessions[0].resumed, true)
  assert.equal(pty.displayTitle(pty.sessions[0]), 'Auth fix')
  assert.equal(pty.focusedId, 'pty-2')

  // Retomar painel encerrado em-place.
  pty.sessions[0].alive = false
  pty.sessions[0].exitCode = 0
  await pty.resumeSession('pty-1')
  assert.equal(pty.sessions[0].alive, true)
  assert.equal(pty.sessions[0].resumed, true)

  // Encerrar os painéis limpa o workspace.
  await pty.kill('pty-1')
  assert.equal(pty.totalCount, 1)
  await pty.kill('pty-2')
  assert.equal(pty.totalCount, 0)
  assert.equal(pty.workspaceOpen, false)

  pty.stop()
})

test('workspace que estava aberto ao fechar reabre automaticamente quando o app fica pronto', async () => {
  calls.length = 0
  workspaceSnapshot = {
    ...workspaceSnapshot,
    state: { ...workspaceSnapshot.state, workspaceOpen: true, dockMode: false },
  }
  setActivePinia(createPinia())
  const { usePtyTerminals } = jiti('../src/features/terminal/usePtyTerminals.ts')
  const pty = usePtyTerminals()

  await pty.start()
  assert.equal(pty.workspaceOpen, false, 'não cobre splash/onboarding antes de ready')

  await pty.setAppReady(true)
  assert.equal(pty.workspaceOpen, true)
  assert.equal(calls.filter((c) => c.command === 'pty_restore_workspace').length, 1)
  assert.equal(pty.sessions.length, 2)

  pty.stop()
})

test('com os terminais no panel, o app não abre a tela cheia ao iniciar', async () => {
  calls.length = 0
  workspaceSnapshot = { ...workspaceSnapshot, state: { ...workspaceSnapshot.state, workspaceOpen: true, dockMode: true } }
  setActivePinia(createPinia())
  const { usePtyTerminals } = jiti('../src/features/terminal/usePtyTerminals.ts')
  const pty = usePtyTerminals()

  await pty.start()
  await pty.setAppReady(true)

  assert.equal(pty.workspaceOpen, false)
  assert.equal(pty.dockMode, true)
  pty.stop()
})
