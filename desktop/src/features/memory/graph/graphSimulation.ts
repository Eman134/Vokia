import type { ContextGraphEdge, ContextGraphNode } from '../learningApi'
import { initialRing, type GraphLayout } from './graphLayout'

export interface SimNode {
  node: ContextGraphNode
  x: number
  y: number
  vx: number
  vy: number
  degree: number
  radius: number
}

const BAND_X = 330
const NODES_PER_SPREAD = 10
const MAX_RING_SPREAD = 1.6
const RING_Y_SQUASH = 0.78
const MIN_RADIUS = 8
const MAX_RADIUS = 18
const RADIUS_PER_SQRT_DEGREE = 3.5
const ITERATIONS = 130
const COOLING_TAIL = 12
const REPULSION = 14500
const MIN_SEPARATION = 125
const SEPARATION_BOOST = 0.3
const SPRING_LENGTH = 155
const SPRING_STIFFNESS = 0.045
const CENTER_GRAVITY = 0.008
const STEP = 0.65
const DAMPING = 0.55
const COLLISION_PASSES = 40
const LABEL_CHAR_WIDTH = 6.2
const LABEL_PADDING = 20
const NODE_HALF_PADDING = 14
const NODE_HALF_HEIGHT_PADDING = 20

interface Bounds {
  cx: number
  cy: number
  minX: number
  maxX: number
  minY: number
  maxY: number
}

function boundsFor(count: number, layout: GraphLayout): { bounds: Bounds; spread: number } {
  const cx = layout.width / 2
  const cy = layout.height / 2
  const spread = Math.max(1, Math.sqrt(count / NODES_PER_SPREAD))
  return {
    spread,
    bounds: { cx, cy, minX: cx - BAND_X * spread, maxX: cx + BAND_X * spread, minY: cy - layout.bandY * spread, maxY: cy + layout.bandY * spread },
  }
}

function degrees(edges: readonly ContextGraphEdge[]): Map<string, number> {
  const degree = new Map<string, number>()
  for (const edge of edges) {
    degree.set(edge.source, (degree.get(edge.source) ?? 0) + 1)
    degree.set(edge.target, (degree.get(edge.target) ?? 0) + 1)
  }
  return degree
}

function seed(nodes: readonly ContextGraphNode[], edges: readonly ContextGraphEdge[], layout: GraphLayout, bounds: Bounds, spread: number): SimNode[] {
  const degreeOf = degrees(edges)
  return nodes.map((node, index) => {
    const angle = (2 * Math.PI * index) / Math.max(1, nodes.length)
    const ring = initialRing(node.kind, layout) * Math.min(MAX_RING_SPREAD, spread)
    const degree = degreeOf.get(node.id) ?? 0
    return {
      node,
      x: bounds.cx + Math.cos(angle) * ring,
      y: bounds.cy + Math.sin(angle) * ring * RING_Y_SQUASH,
      vx: 0,
      vy: 0,
      degree,
      radius: Math.min(MAX_RADIUS, MIN_RADIUS + Math.sqrt(degree) * RADIUS_PER_SQRT_DEGREE),
    }
  })
}

function push(a: SimNode, b: SimNode, dx: number, dy: number, dist: number, force: number): void {
  const fx = (dx / dist) * force
  const fy = (dy / dist) * force
  a.vx -= fx
  a.vy -= fy
  b.vx += fx
  b.vy += fy
}

function repel(sim: SimNode[], cooling: number): void {
  for (let i = 0; i < sim.length; i++) {
    for (let j = i + 1; j < sim.length; j++) {
      const a = sim[i]!
      const b = sim[j]!
      let dx = b.x - a.x
      let dy = b.y - a.y
      let distSq = dx * dx + dy * dy
      if (distSq < 1) {
        dx = 1
        dy = 1
        distSq = 2
      }
      const dist = Math.sqrt(distSq)
      const boost = dist < MIN_SEPARATION ? (MIN_SEPARATION - dist) * SEPARATION_BOOST : 0
      push(a, b, dx, dy, dist, (REPULSION / distSq + boost) * cooling)
    }
  }
}

function attract(sim: SimNode[], edges: readonly ContextGraphEdge[], indexById: Map<string, number>, cooling: number): void {
  for (const edge of edges) {
    const a = sim[indexById.get(edge.source) ?? -1]
    const b = sim[indexById.get(edge.target) ?? -1]
    if (!a || !b) continue
    const dx = b.x - a.x
    const dy = b.y - a.y
    const dist = Math.max(1, Math.sqrt(dx * dx + dy * dy))
    push(a, b, dx, dy, dist, -(dist - SPRING_LENGTH) * SPRING_STIFFNESS * cooling)
  }
}

function settle(sim: SimNode[], bounds: Bounds, cooling: number): void {
  for (const node of sim) {
    node.vx += (bounds.cx - node.x) * CENTER_GRAVITY * cooling
    node.vy += (bounds.cy - node.y) * CENTER_GRAVITY * cooling
    node.x = Math.max(bounds.minX, Math.min(bounds.maxX, node.x + node.vx * STEP))
    node.y = Math.max(bounds.minY, Math.min(bounds.maxY, node.y + node.vy * STEP))
    node.vx *= DAMPING
    node.vy *= DAMPING
  }
}

// Afasta pares cujos círculos ou rótulos ainda se sobrepõem, pelo eixo de menor sobreposição.
function resolveCollisions(sim: SimNode[], layout: GraphLayout): void {
  const halfWidth = (s: SimNode) => Math.max(s.radius + NODE_HALF_PADDING, (Math.min(layout.collisionLabelMax, s.node.label.length) * LABEL_CHAR_WIDTH + LABEL_PADDING) / 2)
  const halfHeight = (s: SimNode) => s.radius + NODE_HALF_HEIGHT_PADDING
  for (let pass = 0; pass < COLLISION_PASSES; pass++) {
    let moved = false
    for (let i = 0; i < sim.length; i++) {
      for (let j = i + 1; j < sim.length; j++) {
        const a = sim[i]!
        const b = sim[j]!
        let dx = b.x - a.x
        let dy = b.y - a.y
        if (dx === 0 && dy === 0) {
          dx = (i % 2 === 0 ? 1 : -1) * 0.5
          dy = (j % 2 === 0 ? 1 : -1) * 0.5
        }
        const overlapX = halfWidth(a) + halfWidth(b) - Math.abs(dx)
        const overlapY = halfHeight(a) + halfHeight(b) - Math.abs(dy)
        if (overlapX <= 0 || overlapY <= 0) continue
        moved = true
        const horizontal = overlapX < overlapY
        const amount = (horizontal ? overlapX : overlapY) / 2 + 0.5
        const sign = (horizontal ? dx : dy) >= 0 ? 1 : -1
        if (horizontal) {
          a.x -= sign * amount
          b.x += sign * amount
        } else {
          a.y -= sign * amount
          b.y += sign * amount
        }
      }
    }
    if (!moved) break
  }
}

// Layout de forças determinístico: o mesmo grafo sempre cai no mesmo desenho.
export function simulateGraph(nodes: readonly ContextGraphNode[], edges: readonly ContextGraphEdge[], layout: GraphLayout): SimNode[] {
  if (nodes.length === 0) return []
  const { bounds, spread } = boundsFor(nodes.length, layout)
  const sim = seed(nodes, edges, layout, bounds, spread)
  const indexById = new Map(sim.map((node, index) => [node.node.id, index]))
  for (let step = 0; step < ITERATIONS; step++) {
    const cooling = 1 - step / (ITERATIONS + COOLING_TAIL)
    repel(sim, cooling)
    attract(sim, edges, indexById, cooling)
    settle(sim, bounds, cooling)
  }
  resolveCollisions(sim, layout)
  return sim
}
