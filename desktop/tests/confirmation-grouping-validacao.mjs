import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { test } from 'node:test'

const require = createRequire(import.meta.url)
const jiti = require('jiti')(import.meta.url)
const { splitVokiaConfirmations } = jiti('../src/features/team/activitySummary.ts')

test('agrupa múltiplas confirmações de responsável em uma única linha expansível', () => {
  const lines = [
    'Atribuições concluídas.',
    '',
    'Responsible of card plano-item-398.1.1 set to Flint.',
    'Responsible of card plano-item-398.1.2 set to Flint.',
    'Responsible of card plano-item-398.3 set to QA.',
    'Responsável do card plano-item-193.2 definido: Lumen.',
  ].join('\n')

  const result = splitVokiaConfirmations(lines)
  assert.equal(result.rest, 'Atribuições concluídas.')
  assert.equal(result.rows.length, 1)
  assert.equal(result.rows[0].count, 4)
  assert.deepEqual(result.rows[0].items, [
    'plano-item-398.1.1 → Flint',
    'plano-item-398.1.2 → Flint',
    'plano-item-398.3 → QA',
    'plano-item-193.2 → Lumen',
  ])
})

test('mantém confirmação única de responsável com chip e agente', () => {
  const result = splitVokiaConfirmations('Responsible of card T6 set to Argo.')
  assert.equal(result.rest, '')
  assert.equal(result.rows.length, 1)
  assert.equal(result.rows[0].count, undefined)
  assert.equal(result.rows[0].chip?.label, 'T6')
  assert.equal(result.rows[0].meta, 'Argo')
})

test('reconhece e agrupa confirmações de etiquetas em PT e EN', () => {
  const lines = [
    'Label frontend added to card plano-item-10.',
    'Etiqueta urgente adicionada ao card plano-item-11.',
    'Label wip removed from card plano-item-12.',
  ].join('\n')

  const result = splitVokiaConfirmations(lines)
  assert.equal(result.rest, '')
  assert.equal(result.rows.length, 2)
  assert.equal(result.rows[0].count, 2)
  assert.deepEqual(result.rows[0].items, ['plano-item-10 (frontend)', 'plano-item-11 (urgente)'])
  assert.equal(result.rows[1].count, undefined)
  assert.equal(result.rows[1].chip?.label, 'plano-item-12')
})

test('reconhece confirmações de card em inglês e preserva texto livre', () => {
  const lines = [
    'Card T1 created: First task.',
    'Card T2 created: Second task.',
    'Tudo pronto por aqui.',
  ].join('\n')

  const result = splitVokiaConfirmations(lines)
  assert.equal(result.rest, 'Tudo pronto por aqui.')
  assert.equal(result.rows.length, 1)
  assert.equal(result.rows[0].count, 2)
})

test('reconhece e agrupa esforço, modo de execução, etapas, plano e critérios', () => {
  const lines = [
    'Effort of card T1 set to Fib 3.',
    'Esforço do card T2 definido como Fib 5.',
    'Execution mode of card T1 set to parallel.',
    'Modo de execução do card T2 definido como sequential.',
    'Stages completed in T1: T1.1, T1.2.',
    'Plano do card T1 gravado.',
    'Critério c1 do plano P1 concluído.',
    'Critério c2 do plano P1 marcado como bloqueado: falta API.',
  ].join('\n')

  const result = splitVokiaConfirmations(lines)
  assert.equal(result.rest, '')
  assert.equal(result.rows.length, 5)
  assert.equal(result.rows[0].count, 2)
  assert.deepEqual(result.rows[0].items, ['T1 → Fib 3', 'T2 → Fib 5'])
  assert.equal(result.rows[1].count, 2)
  assert.deepEqual(result.rows[1].items, ['T1 → parallel', 'T2 → sequential'])
  assert.equal(result.rows[2].chip?.label, 'T1')
  assert.equal(result.rows[2].meta, 'T1.1, T1.2')
  assert.equal(result.rows[3].chip?.label, 'T1')
  assert.equal(result.rows[4].count, 2)
})
