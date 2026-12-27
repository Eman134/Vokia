import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { useDiffViewer } = jiti('../src/features/diff/page/useDiffViewer.ts')

const line = (text) => ({ kind: 'add', text, oldLine: null, newLine: 1 })
const textsOf = (viewer) => viewer.lines.value.map((item) => item.text)

test('a primeira leitura mostra o carregando e depois as linhas', async () => {
  const viewer = useDiffViewer()
  const pending = viewer.show('a', async () => [line('um')])
  assert.equal(viewer.loading.value, true)
  await pending
  assert.equal(viewer.loading.value, false)
  assert.deepEqual(textsOf(viewer), ['um'])
})

test('reler o mesmo conteúdo mantém as linhas na tela, sem carregando', async () => {
  const viewer = useDiffViewer()
  await viewer.show('a', async () => [line('um')])
  const pending = viewer.show('a', async () => [line('dois')])
  assert.equal(viewer.loading.value, false)
  assert.deepEqual(textsOf(viewer), ['um'])
  await pending
  assert.deepEqual(textsOf(viewer), ['dois'])
})

test('releitura sem mudança não troca as linhas, e com mudança troca', async () => {
  const viewer = useDiffViewer()
  await viewer.show('a', async () => [line('um')])
  const shown = viewer.lines.value
  await viewer.show('a', async () => [line('um')])
  assert.equal(viewer.lines.value, shown)
  await viewer.show('a', async () => [line('dois')])
  assert.deepEqual(textsOf(viewer), ['dois'])
})

test('falha na releitura mantém o diff aberto', async () => {
  const viewer = useDiffViewer()
  await viewer.show('a', async () => [line('um')])
  await viewer.show('a', async () => {
    throw new Error('falhou')
  })
  assert.equal(viewer.error.value, null)
  assert.deepEqual(textsOf(viewer), ['um'])
})

test('abrir outro conteúdo volta a mostrar o carregando', async () => {
  const viewer = useDiffViewer()
  await viewer.show('a', async () => [line('um')])
  const pending = viewer.show('b', async () => [line('dois')])
  assert.equal(viewer.loading.value, true)
  await pending
  assert.equal(viewer.loading.value, false)
})

test('resposta atrasada de um pedido superado é descartada', async () => {
  const viewer = useDiffViewer()
  let finishOld
  const old = viewer.show('a', () => new Promise((resolve) => (finishOld = resolve)))
  await viewer.show('b', async () => [line('novo')])
  finishOld([line('velho')])
  await old
  assert.deepEqual(textsOf(viewer), ['novo'])
  assert.equal(viewer.loading.value, false)
})

test('falha aparece como erro e a releitura seguinte se recupera', async () => {
  const viewer = useDiffViewer()
  await viewer.show('a', async () => {
    throw new Error('falhou')
  })
  assert.match(viewer.error.value, /falhou/)
  assert.deepEqual(textsOf(viewer), [])
  await viewer.show('a', async () => [line('um')])
  assert.equal(viewer.error.value, null)
  assert.deepEqual(textsOf(viewer), ['um'])
})

test('limpar descarta a leitura em andamento', async () => {
  const viewer = useDiffViewer()
  let finish
  const pending = viewer.show('a', () => new Promise((resolve) => (finish = resolve)))
  viewer.clear()
  finish([line('velho')])
  await pending
  assert.deepEqual(textsOf(viewer), [])
  assert.equal(viewer.loading.value, false)
})
