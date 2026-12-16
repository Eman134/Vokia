import type { CliPreset, ToolTransport } from './teamApi'

// Presets antigos não declaram `toolTransport`: quem suporta MCP usa o nativo, os demais ficam sem ferramentas.
export function toolTransportOf(preset: Pick<CliPreset, 'toolTransport' | 'supportsMcp'> | undefined): ToolTransport {
  return preset?.toolTransport ?? (preset?.supportsMcp ? 'mcp-native' : 'none')
}

// Agente embutido depende do MCP ou do vokia-cli para agir: provedor sem transporte de ferramentas não serve a ele.
export function hasToolTransport(preset: CliPreset): boolean {
  return toolTransportOf(preset) !== 'none'
}
