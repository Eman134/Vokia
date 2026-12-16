import type { Agent } from '../../team/events'
import type { FlowEdge, FlowPoint, LineKind } from '../flowGraph'

export type EndpointWhich = 'start' | 'end'
export type ScreenPoint = { x: number; y: number }

export interface FlowDiagramEmit {
  (event: 'select', agent: Agent, additive: boolean, point?: ScreenPoint): void
  (event: 'moveNodes', agents: Agent[], dx: number, dy: number): void
  (event: 'moveEndpoint', which: EndpointWhich, point: FlowPoint): void
  (event: 'marquee', agents: Agent[], point?: ScreenPoint): void
  (event: 'clearSelection'): void
  (event: 'link', from: Agent, to: Agent): void
  // As alturas são as do desenho (posição automática inclusa), não só as gravadas.
  (event: 'linkCommunication', from: Agent, to: Agent, fromY: number, toY: number): void
  (event: 'selectLine', key: string): void
  (event: 'selectEndpoint', which: EndpointWhich): void
  (event: 'bend', key: string, offset: number): void
  (event: 'setKind', edge: FlowEdge, kind: LineKind): void
  (event: 'unlink', edge: FlowEdge): void
  (event: 'removeLine', key: string): void
  (event: 'linkStart', to: Agent): void
  (event: 'linkEnd', from: Agent): void
}
