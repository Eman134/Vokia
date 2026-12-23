import assert from 'node:assert/strict'
import { test } from 'node:test'

import '../e2e/registrar-ts.mjs'

const { buildTeamPresetBundleJson } = await import('../src/features/projects/projectTeamPresets.ts')

// Espelha as restrições do banco: um valor fora daqui faz o preset inteiro ser recusado.
const LAYER_KINDS = ['planejar', 'implementar', 'revisar', 'pesquisar', 'livre']
const EDGE_KINDS = ['planejar', 'implementar', 'testar', 'revisar', 'pesquisar']
const EVENTS = ['plano_aprovado', 'tarefa_concluida']

for (const playbook of ['general', 'dev', 'design', 'research', 'ops', 'content']) {
  test(`preset ${playbook} monta um fluxo que o banco aceita`, () => {
    const { payload } = JSON.parse(buildTeamPresetBundleJson(playbook))
    for (const layer of payload.layers) assert.ok(LAYER_KINDS.includes(layer.kind), layer.kind)
    for (const edge of payload.edges) {
      assert.ok(EDGE_KINDS.includes(edge.kind), edge.kind)
      assert.ok(EVENTS.includes(edge.whenEvent), edge.whenEvent)
      assert.equal(edge.action === 'escalar', edge.toNode === '__fim')
    }
    assert.equal(payload.edges.filter((edge) => edge.fromNode === '__inicio').length, 1)
    assert.ok(payload.edges.some((edge) => edge.toNode === '__fim'))
  })
}
