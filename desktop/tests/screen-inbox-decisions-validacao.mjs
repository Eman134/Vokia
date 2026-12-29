// Validação: decisões aparecem no fio da conversa correspondente (incluindo #geral)
// Execução: cd desktop && node --import ./tests/setup-locale.mjs tests/screen-inbox-decisions-validacao.mjs
import assert from 'node:assert/strict'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { decisionMatchesScreen, suggestionFits } = jiti('../src/features/team/conversation/useScreenInbox.ts')
const { buildTimeline } = jiti('../src/features/team/timeline.ts')

const generalCard = { kind: 'pergunta', itemId: null, channelId: 0, agent: 'ember' }
const channelCard = { kind: 'pergunta', itemId: null, channelId: 3, agent: 'ember' }
const dmCard = { kind: 'pergunta', itemId: null, channelId: null, agent: 'ember' }
const threadCard = { kind: 'pergunta', itemId: 'T1', channelId: 0, agent: 'ember' }
const consentCard = { kind: 'consentimento', itemId: null, channelId: null, agent: 'ember' }

const cases = [
  ['decisão do #geral aparece na tela do canal geral', () => {
    assert.equal(decisionMatchesScreen(generalCard, { kind: 'channel', channel: 'geral' }, null, false), true)
    assert.equal(decisionMatchesScreen(generalCard, { kind: 'channel', channel: 3 }, null, false), false)
    assert.equal(decisionMatchesScreen(generalCard, { kind: 'agent', agent: 'ember' }, null, false), false)
  }],
  ['decisão de canal específico só aparece nele e em todas as mensagens', () => {
    assert.equal(decisionMatchesScreen(channelCard, { kind: 'channel', channel: 3 }, null, false), true)
    assert.equal(decisionMatchesScreen(channelCard, { kind: 'channel', channel: 'geral' }, null, false), false)
    assert.equal(decisionMatchesScreen(channelCard, { kind: 'all' }, null, false), true)
  }],
  ['decisão sem canal nem card é do #geral', () => {
    assert.equal(decisionMatchesScreen(dmCard, { kind: 'channel', channel: 'geral' }, null, false), true)
    assert.equal(decisionMatchesScreen(dmCard, { kind: 'channel', channel: 3 }, null, false), false)
  }],
  ['decisão de item só aparece na thread quando não há card vivo', () => {
    assert.equal(decisionMatchesScreen(threadCard, { kind: 'thread', itemId: 'T1' }, 'T1', false), true)
    assert.equal(decisionMatchesScreen(threadCard, { kind: 'thread', itemId: 'T1' }, 'T1', true), false)
    assert.equal(decisionMatchesScreen(threadCard, { kind: 'channel', channel: 'geral' }, null, false), false)
  }],
  ['consentimento segue o escopo de qualquer mensagem e nunca vaza para outro canal', () => {
    const channelConsent = { ...consentCard, channelId: 3 }
    assert.equal(decisionMatchesScreen(channelConsent, { kind: 'channel', channel: 3 }, null, false), true)
    assert.equal(decisionMatchesScreen(channelConsent, { kind: 'channel', channel: 7 }, null, false), false)
    assert.equal(decisionMatchesScreen(channelConsent, { kind: 'channel', channel: 'geral' }, null, false), false)
    assert.equal(decisionMatchesScreen(consentCard, { kind: 'channel', channel: 'geral' }, null, false), true)
    assert.equal(decisionMatchesScreen(consentCard, { kind: 'channel', channel: 7 }, null, false), false)
    assert.equal(decisionMatchesScreen(consentCard, { kind: 'all' }, null, false), true)
    assert.equal(decisionMatchesScreen(consentCard, { kind: 'logs' }, null, false), false)
    assert.equal(decisionMatchesScreen(generalCard, { kind: 'logs' }, null, false), false)
  }],
  ['decisão entra na timeline pela hora de criação e fica fixa mesmo com novas mensagens depois', () => {
    const entries = [
      { type: 'message', id: 'm1', from: 'ember', to: 'user', text: 'Pergunta', time: 1000 },
      { type: 'message', id: 'm2', from: 'ember', to: 'user', text: 'Continuando depois', time: 2000 },
    ]
    const extras = [
      { time: 1100, item: { type: 'decision', key: 'decisao-7', decisionId: 7 } },
    ]
    const items = buildTimeline(entries, false, extras)
    assert.deepEqual(items.map((item) => item.type), ['entry', 'decision', 'entry'])
    assert.equal(items[1].key, 'decisao-7')
  }],
  ['decisão no mesmo milissegundo da mensagem fica depois dela e antes das seguintes', () => {
    const entries = [
      { type: 'message', id: 'm1', from: 'ember', to: 'user', text: 'Pergunta', time: 1000 },
      { type: 'message', id: 'm2', from: 'user', to: 'ember', text: 'Minha resposta', time: 1001 },
    ]
    const extras = [
      { time: 1000, item: { type: 'decision', key: 'decisao-8', decisionId: 8 } },
    ]
    const items = buildTimeline(entries, false, extras)
    assert.deepEqual(items.map((item) => item.type), ['entry', 'decision', 'entry'])
    assert.equal(items[1].key, 'decisao-8')
  }],
  ['sugestão de memória sem sourceCardId aparece em qualquer canal e all (escopo do projeto), mas não em threads ou logs', () => {
    const looseSuggestion = { sourceCardId: null }
    assert.equal(suggestionFits(looseSuggestion, { kind: 'channel', channel: 'geral' }), true)
    assert.equal(suggestionFits(looseSuggestion, { kind: 'all' }), true)
    assert.equal(suggestionFits(looseSuggestion, { kind: 'channel', channel: 3 }), true)
    assert.equal(suggestionFits(looseSuggestion, { kind: 'channel', channel: 'design' }), true)
    assert.equal(suggestionFits(looseSuggestion, { kind: 'thread', itemId: 'T1' }), false)
    assert.equal(suggestionFits(looseSuggestion, { kind: 'logs' }), false)

    const cardSuggestion = { sourceCardId: 'T1' }
    assert.equal(suggestionFits(cardSuggestion, { kind: 'thread', itemId: 'T1' }), true)
    assert.equal(suggestionFits(cardSuggestion, { kind: 'thread', itemId: 'T2' }), false)
    assert.equal(suggestionFits(cardSuggestion, { kind: 'channel', channel: 'geral' }), false)
    assert.equal(suggestionFits(cardSuggestion, { kind: 'channel', channel: 3 }), false)
    assert.equal(suggestionFits(cardSuggestion, { kind: 'all' }), true)
  }],
]

let failed = 0
for (const [name, fn] of cases) {
  try {
    fn()
    console.log(`[PASSOU] ${name}`)
  } catch (e) {
    failed++
    console.error(`[FALHOU] ${name}: ${e.message}`)
  }
}
process.exit(failed ? 1 : 0)
