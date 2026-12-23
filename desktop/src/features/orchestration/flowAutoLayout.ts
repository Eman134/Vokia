import {
  CANVAS_AREA,
  clampEndpoint,
  clampNode,
  FLOW_GEOMETRY,
  type FlowEdge,
  type FlowEndpoints,
  type FlowPoint,
} from './flowGraph'

export interface AutoLayoutResult {
  start: FlowPoint
  end: FlowPoint
  positions: Map<string, FlowPoint>
}

// Próximo ponto livre no canvas para adição com 1 clique sem empilhar nós uns sobre os outros.
export function computeNextFreePoint(
  positions: ReadonlyMap<string, FlowPoint>,
  endpoints: FlowEndpoints,
): FlowPoint {
  const startX = endpoints.start?.x ?? CANVAS_AREA / 2
  const startY = endpoints.start?.y ?? FLOW_GEOMETRY.margin + FLOW_GEOMETRY.endpointRadius
  const placed = [...positions.values()]
  const stepX = FLOW_GEOMETRY.nodeWidth + 48
  const stepY = FLOW_GEOMETRY.nodeHeight + 56
  const baseY = placed.length === 0 ? startY + 110 : Math.max(...placed.map((p) => p.y)) + stepY
  const candidates: FlowPoint[] = [
    { x: startX, y: baseY },
    { x: startX + stepX, y: baseY - stepY },
    { x: startX - stepX, y: baseY - stepY },
    { x: startX + stepX, y: baseY },
    { x: startX - stepX, y: baseY },
  ]
  const overlaps = (candidate: FlowPoint) =>
    placed.some(
      (point) =>
        Math.abs(point.x - candidate.x) < FLOW_GEOMETRY.nodeWidth * 0.85 &&
        Math.abs(point.y - candidate.y) < FLOW_GEOMETRY.nodeHeight * 0.85,
    )
  return clampNode(candidates.find((candidate) => !overlaps(candidate)) ?? { x: startX, y: baseY })
}

// Organiza automaticamente os nós do início ao fim por profundidade no grafo (1 clique).
export function computeAutoLayout(
  allIds: readonly string[],
  edges: readonly FlowEdge[],
  leader: string | null,
  endpoints: FlowEndpoints,
): AutoLayoutResult | null {
  if (allIds.length === 0) return null
  const depth = new Map<string, number>()
  const queue: string[] = []
  if (leader !== null && allIds.includes(leader)) {
    depth.set(leader, 0)
    queue.push(leader)
  }
  while (queue.length > 0) {
    const current = queue.shift()!
    const nextDepth = (depth.get(current) ?? 0) + 1
    for (const edge of edges) {
      if (edge.from === current && !edge.communication && allIds.includes(edge.to) && !depth.has(edge.to)) {
        depth.set(edge.to, nextDepth)
        queue.push(edge.to)
      }
    }
  }
  const maxReached = depth.size > 0 ? Math.max(...depth.values()) : -1
  let orphanRow = maxReached + 1
  for (const id of allIds) {
    if (!depth.has(id)) {
      depth.set(id, orphanRow)
      orphanRow += 1
    }
  }
  const rows = new Map<number, string[]>()
  for (const id of allIds) {
    const row = depth.get(id) ?? 0
    rows.set(row, [...(rows.get(row) ?? []), id])
  }
  const centerX = endpoints.start?.x ?? CANVAS_AREA / 2
  const startY = endpoints.start?.y ?? FLOW_GEOMETRY.margin + FLOW_GEOMETRY.endpointRadius
  const colGap = FLOW_GEOMETRY.nodeWidth + 56
  const rowGap = FLOW_GEOMETRY.nodeHeight + 68
  const start = clampEndpoint({ x: centerX, y: startY })
  const sortedRows = [...rows.keys()].sort((a, b) => a - b)
  const positions = new Map<string, FlowPoint>()
  sortedRows.forEach((rowIndex, visualRow) => {
    const ids = rows.get(rowIndex) ?? []
    const y = startY + 115 + visualRow * rowGap
    const rowStartX = centerX - ((ids.length - 1) * colGap) / 2
    ids.forEach((id, colIndex) => {
      positions.set(id, clampNode({ x: rowStartX + colIndex * colGap, y }))
    })
  })
  const end = clampEndpoint({ x: centerX, y: startY + 115 + sortedRows.length * rowGap })
  return { start, end, positions }
}
