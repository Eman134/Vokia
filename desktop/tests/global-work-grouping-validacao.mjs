import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { groupWorkByProject } = jiti('../src/features/workHub/now/groupWorkByProject.ts')

const ALFA = { id: 1, name: 'Alfa' }
const BETA = { id: 2, name: 'Beta' }
const item = (key, project) => ({ key, project, projectId: project?.id ?? null })
const shape = (groups) =>
  groups.map((group) => [group.project?.name ?? null, group.needsYou.map((entry) => entry.key), group.running.map((entry) => entry.key)])

test('sem itens não há grupos', () => {
  assert.deepEqual(groupWorkByProject([], []), [])
})

test('cada projeto vira um grupo e mantém a ordem dos itens', () => {
  const groups = groupWorkByProject([], [item('a1', ALFA), item('b1', BETA), item('a2', ALFA)])
  assert.deepEqual(shape(groups), [
    ['Alfa', [], ['a1', 'a2']],
    ['Beta', [], ['b1']],
  ])
})

test('projeto que espera o usuário vem primeiro e reúne o que está rodando nele', () => {
  const groups = groupWorkByProject([item('b-pede', BETA)], [item('a1', ALFA), item('b1', BETA)])
  assert.deepEqual(shape(groups), [
    ['Beta', ['b-pede'], ['b1']],
    ['Alfa', [], ['a1']],
  ])
})

test('itens sem projeto ficam em um único grupo no final', () => {
  const groups = groupWorkByProject([item('livre-pede', null)], [item('livre', null), item('a1', ALFA)])
  assert.deepEqual(shape(groups), [
    ['Alfa', [], ['a1']],
    [null, ['livre-pede'], ['livre']],
  ])
})
