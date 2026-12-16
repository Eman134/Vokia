import type { ContextGraphNodeKind } from '../learningApi'

// Moldura do SVG e tamanhos do texto: o painel da página é mais alto que o grafo dentro do modal.
export interface GraphLayout {
  width: number
  height: number
  bandY: number
  ringInset: number
  labelMax: number
  collisionLabelMax: number
  fontSize: number
}

export const PANEL_GRAPH_LAYOUT: GraphLayout = { width: 800, height: 500, bandY: 195, ringInset: 0, labelMax: 28, collisionLabelMax: 28, fontSize: 11.5 }
export const MODAL_GRAPH_LAYOUT: GraphLayout = { width: 800, height: 440, bandY: 180, ringInset: 5, labelMax: 22, collisionLabelMax: 26, fontSize: 11 }

// Anel inicial por tipo: cartões no centro, palavras-chave em volta, decisões e memórias mais longe.
const RING_BY_KIND: Partial<Record<ContextGraphNodeKind, number>> = { card: 110, keyword: 165, decision: 200, memory: 200 }
const OUTER_RING = 235

export function initialRing(kind: ContextGraphNodeKind, layout: GraphLayout): number {
  return (RING_BY_KIND[kind] ?? OUTER_RING) - layout.ringInset
}

export function truncatedLabel(label: string, layout: GraphLayout): string {
  return label.length > layout.labelMax ? `${label.slice(0, layout.labelMax - 1)}…` : label
}
