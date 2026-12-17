// Validação: decisões aparecem no fio da conversa correspondente (incluindo #geral)
// Execução: cd desktop && node --import ./tests/setup-locale.mjs tests/screen-inbox-decisions-validacao.mjs
import assert from 'node:assert/strict'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { decisionMatchesScreen } = jiti('../src/features/team/conversation/useScreenInbox.ts')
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
  ['decisão direta de agente aparece na tela do agente e da cópia', () => {
    assert.equal(decisionMatchesScreen(dmCard, { kind: 'agent', agent: 'ember' }, null, false), true)
    assert.equal(decisionMatchesScreen(dmCard, { kind: 'agent', agent: 'argo' }, null, false), false)
    assert.equal(decisionMatchesScreen(dmCard, { kind: 'copy', copyId: 'ember#2', baseAgent: 'ember', number: 2 }, null, false), true)
    assert.equal(decisionMatchesScreen(dmCard, { kind: 'channel', channel: 'geral' }, null, false), false)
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
    assert.equal(decisionMatchesScreen(consentCard, { kind: 'channel', channel: 'geral' }, null, false), false)
    assert.equal(decisionMatchesScreen(consentCard, { kind: 'all' }, null, false), true)
    assert.equal(decisionMatchesScreen(consentCard, { kind: 'agent', agent: 'ember' }, null, false), true)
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
