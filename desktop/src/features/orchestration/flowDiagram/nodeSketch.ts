import { DEFAULT_JITTER, sketchDiamond, sketchRect } from '../../../ui/sketch/sketchPath'
import { FLOW_GEOMETRY, GATEWAY_HALF, hashSeed } from '../flowGraph'

// O traço de um nó só depende do id: guardado, arrastar o nó apenas move o path pronto.
const sketches = new Map<string, string>()

function cached(id: string, draw: () => string): string {
  let path = sketches.get(id)
  if (path === undefined) {
    path = draw()
    sketches.set(id, path)
  }
  return path
}

export function agentSketch(id: string): string {
  return cached(id, () => sketchRect(FLOW_GEOMETRY.nodeWidth, FLOW_GEOMETRY.nodeHeight, hashSeed(id), DEFAULT_JITTER))
}

export function gatewaySketch(id: string): string {
  return cached(id, () => sketchDiamond(GATEWAY_HALF.width * 2, GATEWAY_HALF.height * 2, hashSeed(id), DEFAULT_JITTER))
}
