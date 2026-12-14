import type { McpTransport } from './mcpApi'

export interface ConnectorCardPayload {
  id: string
  name: string
  transport: McpTransport
  target: string
  enabled: boolean
  toolCount?: number | null
  testError?: string | null
}

const CONNECTOR_COMMENT_RE = /<!--\s*vokia:connector:(\{[\s\S]*?\})\s*-->/g

export function extractConnectorCards(raw: string): { text: string; cards: ConnectorCardPayload[] } {
  const cards: ConnectorCardPayload[] = []
  const cleaned = raw
    .replace(CONNECTOR_COMMENT_RE, (_match, jsonStr: string) => {
      try {
        const parsed = JSON.parse(jsonStr) as Partial<ConnectorCardPayload>
        if (parsed && typeof parsed.id === 'string' && typeof parsed.name === 'string') {
          cards.push({
            id: parsed.id,
            name: parsed.name,
            transport: parsed.transport === 'http' ? 'http' : 'stdio',
            target: typeof parsed.target === 'string' ? parsed.target : '',
            enabled: Boolean(parsed.enabled),
            toolCount: typeof parsed.toolCount === 'number' ? parsed.toolCount : null,
            testError: typeof parsed.testError === 'string' ? parsed.testError : null,
          })
          return ''
        }
      } catch {
        // ignore malformed connector card payload
      }
      return _match
    })
    .trim()

  return { text: cleaned, cards }
}
