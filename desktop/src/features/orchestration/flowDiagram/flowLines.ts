import { DEFAULT_JITTER, sketchQuadratic } from '../../../ui/sketch/sketchPath'
import {
  arcPath,
  borderPoint,
  endLineKey,
  FLOW_GEOMETRY,
  hashSeed,
  lineKey,
  START_LINE_KEY,
  type CompletedFlow,
  type FlowEdge,
  type FlowPoint,
  type HalfSize,
} from '../flowGraph'
import { ASYNC_DASH, COMMUNICATION_DASH } from './flowCanvasStyle'

export interface FlowLine {
  key: string
  d: string
  sketch: string
  middle: FlowPoint
  start: FlowPoint
  end: FlowPoint
  edge: FlowEdge | null
  dash: string | undefined
  arrow: boolean
  communication: boolean
  // Linha do início ou do fim: traço próprio (cheio, na cor do texto), diferente das ligações entre nós.
  endpoint: boolean
}

export interface LineSources {
  links: CompletedFlow
  curves: ReadonlyMap<string, number>
  start: FlowPoint
  end: FlowPoint
  // Só agente lidera o fluxo: o centro vem do posicionamento de agentes, nunca de um gateway.
  leaderCenter: FlowPoint | undefined
  nodeCenter: (id: string) => FlowPoint | undefined
  halfOf: (id: string) => HalfSize
}

interface LineSpec {
  key: string
  from: FlowPoint
  to: FlowPoint
  edge: FlowEdge | null
  dash?: string
  communication?: boolean
  endpoint?: boolean
}

function toLine(spec: LineSpec, curves: ReadonlyMap<string, number>): FlowLine {
  const arc = arcPath(spec.from, spec.to, curves.get(spec.key))
  const communication = spec.communication === true
  return {
    key: spec.key,
    d: arc.d,
    sketch: sketchQuadratic(spec.from, arc.control, spec.to, hashSeed(spec.key), DEFAULT_JITTER),
    middle: arc.middle,
    start: spec.from,
    end: spec.to,
    edge: spec.edge,
    dash: spec.dash,
    arrow: !communication,
    communication,
    endpoint: spec.endpoint === true,
  }
}

function edgeDash(edge: FlowEdge): string | undefined {
  if (edge.communication) return COMMUNICATION_DASH
  return edge.kind === 'async' ? ASYNC_DASH : undefined
}

function manualSpecs(sources: LineSources): LineSpec[] {
  return sources.links.manualEdges.flatMap((edge) => {
    const source = sources.nodeCenter(edge.from)
    const target = sources.nodeCenter(edge.to)
    if (!source || !target) return []
    return [{
      key: lineKey(edge),
      from: borderPoint(source, target, sources.halfOf(edge.from)),
      to: borderPoint(target, source, sources.halfOf(edge.to)),
      edge,
      dash: edgeDash(edge),
      communication: edge.communication === true,
    }]
  })
}

function endpointSpecs(sources: LineSources): LineSpec[] {
  const radius = FLOW_GEOMETRY.endpointRadius
  const specs: LineSpec[] = []
  const leader = sources.leaderCenter
  if (leader) {
    const origin = { x: sources.start.x, y: sources.start.y + radius }
    specs.push({ key: START_LINE_KEY, from: origin, to: borderPoint(leader, origin), edge: null, endpoint: true })
  }
  const target = { x: sources.end.x, y: sources.end.y - radius }
  for (const agent of sources.links.endAgents) {
    const placement = sources.nodeCenter(agent)
    if (!placement) continue
    specs.push({ key: endLineKey(agent), from: borderPoint(placement, target, sources.halfOf(agent)), to: target, edge: null, endpoint: true })
  }
  return specs
}

// Todas as linhas do desenho: entre nós (tipo e remoção) e as do início e do fim (só remoção).
export function buildLines(sources: LineSources): FlowLine[] {
  return [...manualSpecs(sources), ...endpointSpecs(sources)].map((spec) => toLine(spec, sources.curves))
}

export type ToolbarKey = 'sync' | 'async' | 'remove'

const TOOLBAR_GAP = 6
const TOOLBAR_OFFSET = 22
const TOOLBAR_WIDTHS: Record<ToolbarKey, number> = { sync: 76, async: 86, remove: 84 }

export interface LineToolbar {
  key: string
  edge: FlowEdge | null
  y: number
  buttons: { key: ToolbarKey; x: number; width: number; active: boolean }[]
}

// Barra da linha selecionada: tipo (síncrona ou assíncrona) só nas ligações manuais; remoção em todas.
export function lineToolbar(line: FlowLine): LineToolbar {
  const keys: ToolbarKey[] = line.edge ? ['sync', 'async', 'remove'] : ['remove']
  const totalWidth = keys.reduce((sum, key) => sum + TOOLBAR_WIDTHS[key], 0) + TOOLBAR_GAP * (keys.length - 1)
  let x = line.middle.x - totalWidth / 2
  const buttons = keys.map((key) => {
    const button = { key, x, width: TOOLBAR_WIDTHS[key], active: key !== 'remove' && line.edge?.kind === key }
    x += TOOLBAR_WIDTHS[key] + TOOLBAR_GAP
    return button
  })
  return { key: line.key, edge: line.edge, y: line.middle.y + TOOLBAR_OFFSET, buttons }
}
