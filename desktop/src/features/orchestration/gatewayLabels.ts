import { VIEW_COPY } from './orchestrationLabels'
import type { GatewayKind } from './orchestrationTypes'

export function gatewayLabel(kind: GatewayKind): string {
  return kind === 'paralelo' ? VIEW_COPY.gatewayParallel : VIEW_COPY.gatewayExclusive
}

export function gatewayKindLabel(kind: GatewayKind): string {
  return kind === 'paralelo' ? VIEW_COPY.gatewayKindParallel : VIEW_COPY.gatewayKindExclusive
}
