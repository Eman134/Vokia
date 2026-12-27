// Falhas cobertas: reabrir a tela (hot reload, App.vue remontado) registrar os tratadores de novo e aplicar cada evento
// duas vezes; parar durante a abertura deixar um ouvinte órfão; e a mesma linha duas vezes no quadro repetir o texto.
import assert from 'node:assert/strict'
import { afterEach, test } from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)

const listeners = new Map()
const callbacks = new Map()
let nextId = 0
const RESPONSES = { check_connection: true, db_problem: null }

globalThis.window = Object.assign(new EventTarget(), {
  matchMedia: () => ({ matches: false, addEventListener() {}, removeEventListener() {} }),
  __TAURI_INTERNALS__: {
    transformCallback(callback) {
      callbacks.set(++nextId, callback)
      return nextId
    },
    async invoke(command, args) {
      if (command === 'plugin:event|listen') {
        listeners.set(++nextId, { event: args.event, handler: args.handler })
        return nextId
      }
      return command in RESPONSES ? RESPONSES[command] : []
    },
  },
  __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener: (_event, id) => listeners.delete(id) },
})
const frames = []
globalThis.requestAnimationFrame = (callback) => frames.push(callback)

const { createPinia, setActivePinia } = jiti('pinia')
const { useConnection } = jiti('../src/features/team/useConnection.ts')
const { useConsole } = jiti('../src/features/console/useConsole.ts')
const { liveTimeline } = jiti('../src/features/console/liveTimeline.ts')

const PROJECT_ID = 1
const AGENT = 'lumen'
const line = (seq, kind, text) => ({ type: 'console-line', projectId: PROJECT_ID, agent: AGENT, seq, kind, text, time: seq })
const teamListeners = () => [...listeners.values()].filter(({ event }) => event === 'vokia://event')

function emit(payload) {
  for (const { event, handler } of teamListeners()) callbacks.get(handler)({ event, payload })
}
function drainFrames() {
  for (const frame of frames.splice(0)) frame()
}
function shownText() {
  const entries = Object.values(useConsole().entries).flat()
  return liveTimeline(entries, []).map((segment) => segment.text)
}
function fresh() {
  setActivePinia(createPinia())
  listeners.clear()
  return useConnection()
}

// O intervalo de conectividade seguraria o processo aberto quando um teste falha antes do stop.
afterEach(() => useConnection().stop())

test('reabrir a conexão não aplica a mesma linha duas vezes', async () => {
  const connection = fresh()
  await connection.start()
  connection.stop()
  await connection.start()
  assert.equal(connection.startupError, null)
  const applied = []
  useConsole().$onAction(({ name, args }) => name === 'apply' && applied.push(args[0].seq))
  emit(line(1, 'start', ''))
  emit(line(2, 'text', 'Estou montando o novo frame'))
  drainFrames()
  assert.deepEqual(applied, [1, 2])
  assert.deepEqual(shownText(), ['Estou montando o novo frame'])
  connection.stop()
  assert.equal(teamListeners().length, 0)
})

test('parar durante a abertura não deixa ouvinte e a nova abertura escuta uma vez só', async () => {
  const connection = fresh()
  const first = connection.start()
  connection.stop()
  const second = connection.start()
  await Promise.all([first, second])
  assert.equal(teamListeners().length, 1)
  assert.equal(connection.ready, true)
  connection.stop()
  assert.equal(teamListeners().length, 0)
})

test('a mesma linha repetida no mesmo quadro aparece uma vez', () => {
  setActivePinia(createPinia())
  const store = useConsole()
  for (const event of [line(1, 'start', ''), line(2, 'text', 'Olá'), line(2, 'text', 'Olá'), line(3, 'text', 'mundo')]) store.apply(event)
  drainFrames()
  assert.deepEqual(shownText(), ['Olá\nmundo'])
})
