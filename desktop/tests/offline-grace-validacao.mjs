import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { createOfflineGraceController } = jiti('../src/features/team/offlineGrace.ts')

const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms))

test('não exibe offline quando a conexão se recupera dentro do intervalo de tolerância', async () => {
  const states = []
  let reachable = false
  const controller = createOfflineGraceController({
    graceMs: 40,
    checkReachable: async () => reachable,
    onOnlineChange: (online) => states.push(online),
  })

  controller.markPotentiallyOffline()
  await wait(15)
  reachable = true
  controller.markOnline()
  await wait(50)

  assert.deepEqual(states, [])
  controller.dispose()
})

test('não exibe offline se a checagem ao fim do intervalo confirmar conexão lenta mas ativa', async () => {
  const states = []
  const controller = createOfflineGraceController({
    graceMs: 30,
    checkReachable: async () => true,
    onOnlineChange: (online) => states.push(online),
  })

  controller.markPotentiallyOffline()
  await wait(50)

  assert.deepEqual(states, [])
  controller.dispose()
})

test('transiciona para offline após o intervalo quando segue sem conexão e volta imediatamente ao reconectar', async () => {
  const states = []
  const controller = createOfflineGraceController({
    graceMs: 30,
    checkReachable: async () => false,
    onOnlineChange: (online) => states.push(online),
  })

  controller.markPotentiallyOffline()
  assert.deepEqual(states, [])
  await wait(50)
  assert.deepEqual(states, [false])

  controller.markOnline()
  assert.deepEqual(states, [false, true])
  controller.dispose()
})
