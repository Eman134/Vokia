import test from 'node:test'
import assert from 'node:assert/strict'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const {
  AGENT_SECTIONS_STORAGE_KEY,
  groupAgentsBySection,
  makeSectionId,
  normalizeSectionName,
  readStoredSections,
  sanitizeSectionsState,
  writeStoredSections,
} = jiti('../src/features/agents/agentSections.ts')

const VOKIA_SECTION = { id: 'time-padrao', name: 'Vokia', collapsed: false }
const PINNED_ASSIGNMENTS = { ember: VOKIA_SECTION.id, advisor: VOKIA_SECTION.id }

test('normalizeSectionName remove espaços extras e limita comprimento', () => {
  assert.equal(normalizeSectionName('  Engenharia   Core  '), 'Engenharia Core')
  assert.equal(normalizeSectionName('   '), '')
  assert.equal(normalizeSectionName('a'.repeat(80)).length, 40)
})

test('makeSectionId gera slug único sem acentos e desambigua colisões', () => {
  const existing = new Set(['revisao', 'revisao-2'])
  assert.equal(makeSectionId('Revisão', new Set()), 'revisao')
  assert.equal(makeSectionId('Revisão', existing), 'revisao-3')
})

test('sanitizeSectionsState descarta seções inválidas e atribuições órfãs', () => {
  const clean = sanitizeSectionsState({
    sections: [
      { id: 'eng', name: 'Engenharia', collapsed: true },
      { id: 'eng', name: 'Duplicada' },
      { id: '', name: 'Sem id' },
      { id: 'vazia', name: '   ' },
    ],
    assignments: {
      ember: 'eng',
      axiom: 'eng',
      vexa: 'inexistente',
    },
    uncategorizedCollapsed: true,
  })
  assert.deepEqual(clean, {
    sections: [VOKIA_SECTION, { id: 'eng', name: 'Engenharia', collapsed: true }],
    assignments: { ...PINNED_ASSIGNMENTS, axiom: 'eng' },
    uncategorizedCollapsed: true,
    defaultSeeded: false,
  })
})

test('readStoredSections e writeStoredSections persistem e recuperam com segurança', () => {
  const map = new Map()
  const storage = {
    getItem: (key) => map.get(key) ?? null,
    setItem: (key, value) => map.set(key, value),
  }
  const state = {
    sections: [VOKIA_SECTION, { id: 'ops', name: 'Operações', collapsed: false }],
    assignments: { ...PINNED_ASSIGNMENTS, axiom: 'ops' },
    uncategorizedCollapsed: false,
    defaultSeeded: false,
  }
  writeStoredSections(state, storage)
  assert.ok(map.has(AGENT_SECTIONS_STORAGE_KEY))
  assert.deepEqual(readStoredSections(storage), state)

  // JSON corrompido cai no estado vazio sem lançar
  map.set(AGENT_SECTIONS_STORAGE_KEY, '{invalido')
  assert.deepEqual(readStoredSections(storage), {
    sections: [VOKIA_SECTION],
    assignments: PINNED_ASSIGNMENTS,
    uncategorizedCollapsed: false,
    defaultSeeded: false,
  })
})

test('groupAgentsBySection separa por seção, agrupa sem seção ao final e expande na busca', () => {
  const agents = [{ id: 'ember' }, { id: 'vexa' }, { id: 'axiom' }]
  const state = {
    sections: [
      { id: 'eng', name: 'Engenharia', collapsed: true },
      { id: 'vazia', name: 'Revisão', collapsed: false },
    ],
    assignments: { ember: 'eng' },
    uncategorizedCollapsed: true,
  }

  const normal = groupAgentsBySection(agents, state)
  assert.equal(normal.length, 3)
  assert.equal(normal[0].id, 'eng')
  assert.equal(normal[0].collapsed, true)
  assert.deepEqual(normal[0].agents.map((a) => a.id), ['ember'])
  assert.equal(normal[1].id, 'vazia')
  assert.deepEqual(normal[1].agents, [])
  assert.equal(normal[2].id, null)
  assert.equal(normal[2].collapsed, true)
  assert.deepEqual(normal[2].agents.map((a) => a.id), ['vexa', 'axiom'])

  // Durante busca: oculta seções sem resultados e força expansão
  const searching = groupAgentsBySection([agents[0]], state, { searching: true })
  assert.equal(searching.length, 1)
  assert.equal(searching[0].id, 'eng')
  assert.equal(searching[0].collapsed, false)
})
