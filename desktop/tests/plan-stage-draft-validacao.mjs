// Edição de etapas do plano na página de Artefatos: rascunho editável <-> #lote/#roteiro.
// Execução: cd desktop && node tests/plan-stage-draft-validacao.mjs
// Formas de falha cobertas: salvar perde modelo ou apos, reordenar/remover deixa apos apontando para a etapa errada
// ou para frente (o backend recusa), a dependência padrão vira apos explícito, apos:0 se perde, etapa sem título
// desloca a numeração, etapa sem roteiro ganha #roteiro vazio e separadores do protocolo nos campos 4W quebram a leitura.
import assert from 'node:assert/strict'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { draftsOf, lotsOf, emptyDraft } = jiti('../src/features/artifacts/planStageDraft.ts')
const { parseProposal, serializeProposal } = jiti('../src/features/backlog/planProposal.ts')

const results = []
function test(name, fn) {
  try {
    fn()
    results.push({ name, passed: true })
    console.log(`[PASSOU] ${name}`)
  } catch (error) {
    results.push({ name, passed: false, error: error.message })
    console.error(`[FALHOU] ${name}: ${error.message}`)
  }
}

const PLAN = [
  '#plano-pronto',
  '#lote 1|Base|Criar a tabela de sessões|Criar tabela; Criar API',
  '#roteiro 1|quem:hefesto~modelo:claude-sonnet~apos:0~ctx:O login precisa persistir~arq:src/db.rs, src/api.rs~passo:Criar migração~passo:Expor rota~pronto:Testes passam~nao:Não mexer na UI',
  '#lote 2|Tela|Montar a tela de login|Formulário',
  '#roteiro 2|quem:vexa~ctx:Usuário entra pela tela',
  '#lote 3|Revisão|Revisar tudo|Ler o diff',
  '#roteiro 3|quem:sentry~apos:1, 2',
  '#lote 4|Docs|Documentar|README',
].join('\n')

function roundTrip(drafts) {
  const proposal = parseProposal(PLAN)
  return parseProposal(serializeProposal({ ...proposal, lots: lotsOf(drafts) }))
}

test('sem edição, salvar devolve o mesmo protocolo (modelo, apos:0, apos explícito e etapa sem roteiro)', () => {
  const proposal = parseProposal(PLAN)
  const saved = serializeProposal({ ...proposal, lots: lotsOf(draftsOf(proposal.lots)) })
  assert.equal(saved, serializeProposal(proposal))
})

test('o rascunho expõe os 4W e a tarefa com os campos do roteiro', () => {
  const [base] = draftsOf(parseProposal(PLAN).lots)
  assert.equal(base.what, 'Criar a tabela de sessões')
  assert.equal(base.why, 'O login precisa persistir')
  assert.equal(base.where, 'src/db.rs, src/api.rs')
  assert.equal(base.tasks, 'Criar tabela\nCriar API')
  assert.equal(base.steps, 'Criar migração\nExpor rota')
  assert.equal(base.done, 'Testes passam')
  assert.equal(base.limits, 'Não mexer na UI')
  assert.equal(base.who, 'hefesto')
  assert.equal(base.model, 'claude-sonnet')
})

test('editar os 4W não perde o modelo nem as dependências', () => {
  const drafts = draftsOf(parseProposal(PLAN).lots)
  drafts[0].why = 'Sessão sobrevive ao reinício'
  drafts[2].what = 'Revisar a entrega'
  const lots = roundTrip(drafts).lots
  assert.equal(lots[0].script.model, 'claude-sonnet')
  assert.equal(lots[0].script.block.context, 'Sessão sobrevive ao reinício')
  assert.deepEqual(lots[0].script.after, [])
  assert.deepEqual(lots[2].script.after, [1, 2])
  assert.equal(lots[2].meta, 'Revisar a entrega')
})

test('dependência padrão (etapa anterior) continua implícita', () => {
  const lots = roundTrip(draftsOf(parseProposal(PLAN).lots)).lots
  assert.equal(lots[1].script.after, undefined)
  assert.equal(lots[3].script, undefined, 'etapa sem roteiro não ganha #roteiro')
})

test('reordenar renumera o apos para a etapa certa e descarta o que ficaria para frente', () => {
  const drafts = draftsOf(parseProposal(PLAN).lots)
  // Revisão (dependia de Base e Tela) sobe para antes da Tela: Tela agora vem depois dela.
  const reordered = [drafts[0], drafts[2], drafts[1], drafts[3]]
  const lots = roundTrip(reordered).lots
  assert.deepEqual(lots.map((lot) => lot.title), ['Base', 'Revisão', 'Tela', 'Docs'])
  assert.deepEqual(lots[1].script.after, [1], 'Tela ficou depois; só Base continua antes')
})

test('remover a dependência renumera as outras e, sem nenhuma, volta ao padrão', () => {
  const drafts = draftsOf(parseProposal(PLAN).lots)
  const withoutTela = [drafts[0], drafts[2], drafts[3]]
  assert.deepEqual(roundTrip(withoutTela).lots[1].script.after, [1])
  const withoutBoth = [drafts[2], drafts[3]]
  assert.equal(roundTrip(withoutBoth).lots[0].script.after, undefined)
})

test('etapa sem título não vira #lote nem desloca a numeração das dependências', () => {
  const drafts = draftsOf(parseProposal(PLAN).lots)
  const blank = emptyDraft()
  const lots = roundTrip([drafts[0], blank, drafts[1], drafts[2], drafts[3]]).lots
  assert.equal(lots.length, 4)
  assert.deepEqual(lots[2].script.after, [1, 2])
})

test('etapa nova com só a tarefa preenchida não ganha #roteiro', () => {
  const blank = emptyDraft()
  blank.title = 'Publicar'
  blank.tasks = 'Gerar build'
  const [lot] = lotsOf([blank])
  assert.equal(lot.script, undefined)
  assert.equal(lot.tasks, 'Gerar build')
})

test('quem escolhido sozinho cria o #roteiro só com quem', () => {
  const blank = emptyDraft()
  blank.title = 'Publicar'
  blank.who = 'kairo'
  const reparsed = parseProposal(serializeProposal({ estimate: '', risk: '', tags: [], summary: '', lots: lotsOf([blank]) }))
  assert.equal(reparsed.lots[0].script.who, 'kairo')
})

test('separadores do protocolo nos 4W não criam campos nem lotes extras', () => {
  const drafts = draftsOf(parseProposal(PLAN).lots)
  drafts[0].what = 'Criar | tabela'
  drafts[0].why = 'porque ~ sim\nem duas linhas'
  drafts[0].where = 'a,b.rs, c.rs'
  const lots = roundTrip(drafts).lots
  assert.equal(lots.length, 4)
  assert.equal(lots[0].meta, 'Criar   tabela')
  assert.equal(lots[0].script.block.context, 'porque   sim em duas linhas')
  assert.deepEqual(lots[0].script.block.files, ['a', 'b.rs', 'c.rs'])
  assert.deepEqual(lots[0].script.block.steps, ['Criar migração', 'Expor rota'])
})

const failed = results.filter((result) => !result.passed).length
console.log(`\nTotal: ${results.length} | Passaram: ${results.length - failed} | Falharam: ${failed}`)
process.exit(failed > 0 ? 1 : 0)
