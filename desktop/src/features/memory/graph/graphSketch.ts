import { DEFAULT_JITTER, sketchDiamond, sketchEllipse, sketchQuadratic, sketchRect } from '../../../ui/sketch/sketchPath'
import type { ContextGraphEdge } from '../learningApi'
import type { SimNode } from './graphSimulation'

// Curvatura da aresta: o ponto de controle sai do meio na perpendicular, proporcional ao comprimento.
const EDGE_BEND = 0.11

interface NodeShape {
  draw: (size: number, seed: number, jitter: number) => string
  extra: number
  offset: number
  jitter: number
}

const DIAMOND: NodeShape = { draw: (s, seed, j) => sketchDiamond(s, s, seed, j), extra: 4, offset: 2, jitter: 0.9 }
const SQUARE: NodeShape = { draw: (s, seed, j) => sketchRect(s, s, seed, j), extra: 2, offset: 1, jitter: 0.85 }
const ELLIPSE: NodeShape = { draw: (s, seed, j) => sketchEllipse(s, s, seed, j), extra: 3, offset: 1.5, jitter: 0.9 }

function shapeOf(sim: SimNode): NodeShape {
  if (sim.node.kind === 'decision') return DIAMOND
  if (sim.node.kind === 'artifact') return SQUARE
  return ELLIPSE
}

// FNV-1a: semente estável por id para o traço "à mão" não tremer a cada render.
export function hashSeed(id: string): number {
  let hash = 2166136261
  for (let i = 0; i < id.length; i += 1) {
    hash ^= id.charCodeAt(i)
    hash = Math.imul(hash, 16777619)
  }
  return hash >>> 0
}

export function nodeSketchPath(sim: SimNode): string {
  const shape = shapeOf(sim)
  return shape.draw(sim.radius * 2 + shape.extra, hashSeed(sim.node.id), DEFAULT_JITTER * shape.jitter)
}

export function nodeSketchOffset(sim: SimNode): number {
  return sim.radius + shapeOf(sim).offset
}

export function edgeSketchPath(edge: ContextGraphEdge, from: SimNode, to: SimNode): string {
  const dx = to.x - from.x
  const dy = to.y - from.y
  const control = { x: (from.x + to.x) / 2 - dy * EDGE_BEND, y: (from.y + to.y) / 2 + dx * EDGE_BEND }
  return sketchQuadratic({ x: from.x, y: from.y }, control, { x: to.x, y: to.y }, hashSeed(edge.id), DEFAULT_JITTER)
}
