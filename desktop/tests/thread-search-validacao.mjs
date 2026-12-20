// Validação da busca dentro da conversa: o que conta como ocorrência e em que ordem as chaves saem.
// Execução: cd desktop && node tests/thread-search-validacao.mjs
import assert from 'node:assert/strict'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { findMatchKeys, normalizeForSearch } = jiti('../src/features/team/conversation/threadSearch.ts')

const message = (time, from, text, extra = {}) => ({ type: 'message', time, from, to: 'user', text, projectId: 1, ...extra })
const entry = (m) => ({ type: 'entry', key: `e${m.time}`, entry: m })
const group = (...messages) => ({ type: 'group', key: `g${messages[0].time}`, messages })
const results = []
function test(name, fn) {
  try {
    fn()
    results.push(true)
    console.log(`[PASSOU] ${name}`)
  } catch (error) {
    results.push(false)
    console.error(`[FALHOU] ${name}: ${error.message}`)
  }
}

test('ignora caixa e acento nos dois lados', () => {
  assert.equal(normalizeForSearch('Reunião'), 'reuniao')
  const timeline = [entry(message(1, 'ember', 'Marcamos a REUNIÃO de sexta'))]
  assert.deepEqual(findMatchKeys(timeline, 'reuniao'), ['1:ember'])
  assert.deepEqual(findMatchKeys(timeline, 'REUNIÃO'), ['1:ember'])
})

test('devolve mensagens soltas e de grupos na ordem da conversa, da mais antiga para a mais nova', () => {
  const timeline = [
    entry(message(1, 'ember', 'deploy falhou')),
    group(message(2, 'argo', 'sem relação'), message(3, 'argo', 'o deploy voltou')),
    entry(message(4, 'user', 'Deploy ok?', { to: 'ember' })),
  ]
  assert.deepEqual(findMatchKeys(timeline, 'deploy'), ['1:ember', '3:argo', '4:user'])
})

test('termo vazio ou só com espaços não acha nada', () => {
  const timeline = [entry(message(1, 'ember', 'qualquer coisa'))]
  assert.deepEqual(findMatchKeys(timeline, ''), [])
  assert.deepEqual(findMatchKeys(timeline, '   '), [])
})

test('cards de execução, decisões e entradas sem texto de mensagem não entram', () => {
  const timeline = [
    { type: 'task-run', key: 'r1', executionId: 1 },
    { type: 'decision', key: 'd1', decisionId: 1 },
    entry({ type: 'notice', time: 5, text: 'deploy em notice' }),
    entry(message(6, 'ember', 'deploy real')),
  ]
  assert.deepEqual(findMatchKeys(timeline, 'deploy'), ['6:ember'])
})

test('termo sem ocorrência devolve lista vazia', () => {
  assert.deepEqual(findMatchKeys([entry(message(1, 'ember', 'oi'))], 'xyz'), [])
})

if (results.includes(false)) process.exit(1)
console.log('\nTodos passaram')
