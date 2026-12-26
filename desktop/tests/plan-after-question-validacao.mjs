// Falhas cobertas: card preso em "Escrevendo plano" quando o plano chega num turno posterior à pergunta; ajuste que
// perde a espera por causa do plano antigo ainda gravado; plano gravado que não aparece com a pergunta aberta; erro ou
// cancelamento que esvazia o card com plano gravado.
import assert from 'node:assert/strict'
import { beforeEach, test } from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { createPinia, setActivePinia } = jiti('pinia')
const { nextTick } = jiti('vue')
const { useBacklog } = jiti('../src/features/backlog/useBacklog.ts')
const { useItemPlan } = jiti('../src/features/backlog/useItemPlan.ts')
const { useProjects } = jiti('../src/features/projects/useProjects.ts')
const { useDecisions } = jiti('../src/features/decisions/useDecisions.ts')
const { useRequests } = jiti('../src/features/team/useRequests.ts')

const ID = 'T1'
const ITEM = { id: ID, title: 'Mensagens', type: 'task', state: 'vazio', column: 'Backlog', tags: [], links: [] }
const OLD = '#plano-pronto\n#lote 1|Antigo|a|b'
const NEW = '#plano-pronto\n#lote 1|Novo|a|b'

let backlog
let plan
let settle
let saved

const entry = (proposal) => ({ itemId: ID, state: 'proposto', proposal, agent: 'ember' })
// Cada recarga entrega objetos novos, como a leitura do banco.
const reload = async () => {
  backlog.planEntries = saved === undefined ? [] : [entry(saved)]
  await nextTick()
}

beforeEach(async () => {
  setActivePinia(createPinia())
  useProjects().projects = [{ id: 1, name: 'P', selected: true }]
  backlog = useBacklog()
  backlog.items = [ITEM]
  backlog.reloadAfterAgentChange = reload
  saved = undefined
  useRequests().send = async (_text, _agent, options) => {
    settle = options.onSettled
    return true
  }
  Object.defineProperty(useDecisions(), 'pending', { value: [{ itemId: ID, projectId: 1 }] })
  plan = useItemPlan()
})

test('plano gravado depois da pergunta encerra a espera', async () => {
  void plan.requestAndWait(ID)
  await settle('finished')
  assert.equal(plan.stateOf(ID), 'gerando')

  saved = NEW
  await reload()
  assert.equal(plan.stateOf(ID), 'proposto')
})

test('plano já gravado no turno da pergunta aparece sem esperar a resposta', async () => {
  void plan.requestAndWait(ID)
  saved = NEW
  await reload()
  assert.equal(plan.stateOf(ID), 'gerando', 'o turno ainda está em andamento')

  await settle('finished')
  assert.equal(plan.stateOf(ID), 'proposto')
})

test('ajuste que gera pergunta só termina quando a proposta muda', async () => {
  saved = OLD
  await reload()
  await plan.adjust(ID, 'mais um lote')
  await settle('finished')
  assert.equal(plan.stateOf(ID), 'gerando')

  saved = NEW
  await reload()
  assert.equal(plan.planOf(ID).proposal, NEW)
  assert.equal(plan.stateOf(ID), 'proposto')
})

test('pedido que falha depois de gravar o plano mantém a proposta no card', async () => {
  void plan.requestAndWait(ID)
  saved = NEW
  await reload()
  const { useFeed } = jiti('../src/features/team/useFeed.ts')
  useFeed().feed.push({ type: 'error', projectId: 1, message: 'A tarefa parou' })
  await nextTick()
  assert.equal(plan.stateOf(ID), 'proposto')
})

test('ajuste cancelado devolve a proposta anterior', async () => {
  saved = OLD
  await reload()
  await plan.adjust(ID, 'mais um lote')
  plan.cancel(ID)
  await settle('cancelled')
  assert.equal(plan.planOf(ID).proposal, OLD)
  assert.equal(plan.stateOf(ID), 'proposto')
})

test('falha sem plano gravado mostra o motivo', async () => {
  void plan.requestAndWait(ID)
  const { useFeed } = jiti('../src/features/team/useFeed.ts')
  useFeed().feed.push({ type: 'error', projectId: 1, message: 'A tarefa parou' })
  await nextTick()
  assert.equal(plan.planOf(ID).error, 'A tarefa parou')
})
