// Validação: /btw aceita @agente no início (por nome ou id) e remove a menção da pergunta
// Execução: cd desktop && node --import ./tests/setup-locale.mjs tests/btw-target-validacao.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { parseBtwTarget, parseLocalCommand } = jiti('../src/features/team/slashCommands.ts')

const agents = [
  { id: 'ember', name: 'Ember' },
  { id: 'argo', name: 'Argo' },
  { id: 'agent9', name: 'QA Geral' },
]

test('parseBtwTarget extrai agente pelo nome ou id no início e limpa a pergunta', () => {
  assert.deepEqual(parseBtwTarget('@Argo qual o status da task?', agents), {
    agentId: 'argo',
    question: 'qual o status da task?',
  })
  assert.deepEqual(parseBtwTarget('@agent9: já rodou os testes?', agents), {
    agentId: 'agent9',
    question: 'já rodou os testes?',
  })
  assert.deepEqual(parseBtwTarget('@QA Geral tudo certo?', agents), {
    agentId: 'agent9',
    question: 'tudo certo?',
  })
})

test('parseBtwTarget sem @ mantém agente nulo e pergunta intacta', () => {
  assert.deepEqual(parseBtwTarget('qual o status?', agents), {
    agentId: null,
    question: 'qual o status?',
  })
})

test('parseBtwTarget com apenas @agente devolve pergunta vazia', () => {
  assert.deepEqual(parseBtwTarget('@Argo', agents), {
    agentId: 'argo',
    question: '',
  })
  const local = parseLocalCommand('/btw @Argo')
  assert.equal(local?.action, 'btw')
  assert.deepEqual(parseBtwTarget(local.arg, agents), {
    agentId: 'argo',
    question: '',
  })
})
