import assert from 'node:assert/strict'
import { test } from 'node:test'

import '../e2e/registrar-ts.mjs'

const { buildTeamPresetBundleJson } = await import('../src/features/projects/projectTeamPresets.ts')

// Espelha as restrições do banco e regras V1-V7 de flowValidation.ts / flow_validation.rs.
const LAYER_KINDS = ['planejar', 'implementar', 'revisar', 'pesquisar', 'livre']
const EDGE_KINDS = ['planejar', 'implementar', 'testar', 'revisar', 'pesquisar']
const EVENTS = ['plano_aprovado', 'tarefa_concluida']
const MODEL_TIERS = ['basic', 'intermediate', 'advanced']
const CANVAS_MAX = 1600
const SAME_LEVEL_TOLERANCE = 38

function reach(edges, from, backwards) {
  const seen = new Set()
  const pending = [from]
  while (pending.length > 0) {
    const node = pending.pop()
    for (const edge of edges) {
      const near = backwards ? edge.toNode : edge.fromNode
      const far = backwards ? edge.fromNode : edge.toNode
      if (near === node && !seen.has(far)) {
        seen.add(far)
        pending.push(far)
      }
    }
  }
  return seen
}

function validatePresetFlow(payload) {
  const problems = []
  const flow = payload.edges.filter((edge) => edge.link === 'fluxo')
  const levelOf = new Map(payload.placements.map((p) => [p.agentSlug, p.posY]))
  const gatewayKind = new Map(payload.gateways.map((g) => [g.key, g.kind]))

  if (flow.filter((e) => e.fromNode === '__inicio').length !== 1) problems.push('V1')
  if (!flow.some((e) => e.toNode === '__fim')) problems.push('V2')
  for (const p of payload.placements) {
    if (!flow.some((e) => e.toNode === p.agentSlug) || !flow.some((e) => e.fromNode === p.agentSlug)) {
      problems.push(`V3:${p.agentSlug}`)
    }
  }
  const fromStart = reach(flow, '__inicio', false)
  const toEnd = reach(flow, '__fim', true)
  for (const id of [...levelOf.keys(), ...gatewayKind.keys()]) {
    if (!fromStart.has(id) || !toEnd.has(id)) problems.push(`V4:${id}`)
  }
  for (const gw of payload.gateways) {
    const entries = flow.filter((e) => e.toNode === gw.key)
    const exits = flow.filter((e) => e.fromNode === gw.key)
    const ok =
      gw.kind === 'paralelo'
        ? (entries.length === 1 && exits.length >= 2) || (entries.length >= 2 && exits.length === 1)
        : entries.length === 1 &&
          exits.length >= 2 &&
          new Set(exits.map((e) => e.whenEvent)).size === exits.length &&
          exits.filter((e) => e.isDefault).length === 1
    if (!ok) problems.push(`V5:${gw.key}`)
  }
  for (const edge of payload.edges.filter((e) => e.link === 'comunicacao')) {
    const fromY = levelOf.get(edge.fromNode)
    const toY = levelOf.get(edge.toNode)
    if (fromY === undefined || toY === undefined || Math.abs(fromY - toY) > SAME_LEVEL_TOLERANCE) {
      problems.push(`V6:${edge.fromNode}->${edge.toNode}`)
    }
  }
  const known = (id) => id === '__inicio' || id === '__fim' || levelOf.has(id) || gatewayKind.has(id)
  for (const edge of payload.edges) {
    for (const id of [edge.fromNode, edge.toNode]) {
      if (!known(id)) problems.push(`V7:${id}`)
    }
  }
  return problems
}

for (const playbook of ['general', 'dev', 'design', 'research', 'ops', 'content']) {
  test(`preset ${playbook} monta um fluxo válido (V1-V7) com agentes e roles`, () => {
    const { payload } = JSON.parse(buildTeamPresetBundleJson(playbook))
    assert.ok(payload.roles.length > 0, 'preset deve incluir roles')
    assert.ok(payload.agents.length > 0, 'preset deve incluir agentes')
    assert.ok(payload.leaderAgentSlug, 'preset deve definir líder')
    for (const agent of payload.agents) assert.ok(MODEL_TIERS.includes(agent.modelTier), `${agent.slug} sem nível`)
    assert.ok(payload.startX >= 0 && payload.startX <= CANVAS_MAX)
    assert.ok(payload.startY >= 0 && payload.startY <= CANVAS_MAX)
    assert.ok(payload.endX >= 0 && payload.endX <= CANVAS_MAX)
    assert.ok(payload.endY >= 0 && payload.endY <= CANVAS_MAX)

    for (const layer of payload.layers) assert.ok(LAYER_KINDS.includes(layer.kind), layer.kind)
    for (const gateway of payload.gateways) {
      assert.ok(gateway.key.startsWith('gw-'), gateway.key)
      assert.ok(gateway.posX >= 0 && gateway.posX <= CANVAS_MAX)
      assert.ok(gateway.posY >= 0 && gateway.posY <= CANVAS_MAX)
    }
    for (const placement of payload.placements) {
      assert.ok(placement.posX >= 0 && placement.posX <= CANVAS_MAX)
      assert.ok(placement.posY >= 0 && placement.posY <= CANVAS_MAX)
    }
    for (const edge of payload.edges) {
      assert.ok(EDGE_KINDS.includes(edge.kind), edge.kind)
      assert.ok(EVENTS.includes(edge.whenEvent), edge.whenEvent)
      assert.equal(edge.action === 'escalar', edge.toNode === '__fim')
    }

    const problems = validatePresetFlow(payload)
    assert.deepEqual(problems, [], `preset ${playbook} retornou problemas: ${JSON.stringify(problems)}`)
  })
}
