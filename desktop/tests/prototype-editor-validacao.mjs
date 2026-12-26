// Validação: só um protótipo ativo por vez, com a aba principal mandando sobre o painel
// Execução: cd desktop && node --import ./tests/setup-locale.mjs tests/prototype-editor-validacao.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { createPinia, setActivePinia } = jiti('pinia')
const { usePrototypeEditor } = jiti('../src/features/prototype/usePrototypeEditor.ts')

const noop = () => {}
const handlers = { requestFrame: noop, createCard: noop, fitView: noop, autoArrange: noop, closeEditBox: noop, exportHtml: noop }

test('a aba principal vira a dona e a saída do painel não solta a ligação dela', () => {
  setActivePinia(createPinia())
  const editor = usePrototypeEditor()
  const panel = Symbol('painel')
  const main = Symbol('principal')

  editor.attach(panel, handlers, { placement: 'panel', documentId: 'prototipo-1' })
  assert.equal(editor.mainDocumentId, null, 'sem aba principal o painel pode abrir')
  assert.equal(editor.active, true)

  editor.attach(main, handlers, { placement: 'main', documentId: 'prototipo-1' })
  assert.equal(editor.mainDocumentId, 'prototipo-1')

  editor.detach(panel)
  assert.equal(editor.mainDocumentId, 'prototipo-1', 'o painel recolhido não derruba a principal')
  assert.equal(editor.active, true)
})

test('trocar de protótipo na principal atualiza o dono e sair devolve o painel', () => {
  setActivePinia(createPinia())
  const editor = usePrototypeEditor()
  const main = Symbol('principal')

  editor.attach(main, handlers, { placement: 'main', documentId: 'prototipo-1' })
  editor.attach(main, handlers, { placement: 'main', documentId: 'prototipo-2' })
  assert.equal(editor.mainDocumentId, 'prototipo-2')

  editor.detach(main)
  assert.equal(editor.mainDocumentId, null)
  assert.equal(editor.active, false)
  assert.equal(editor.panel, null)
})
