export type EntityCardType =
  | 'artifact'
  | 'plan'
  | 'backlog'
  | 'sprint'
  | 'milestone'
  | 'memory'
  | 'channel'
  | 'artifact_group'
  | 'agent'
  | 'role'
  | 'project'

export interface EntityCardPayload {
  type: EntityCardType
  id: string
  title: string
  kind?: string
  subtitle?: string
  excerpt?: string
  badge?: string
  filePath?: string | null
  tabCount?: number
  meta?: string[]
  targetId?: string
  saved?: boolean
}

const VALID_TYPES = new Set<EntityCardType>([
  'artifact',
  'plan',
  'backlog',
  'sprint',
  'milestone',
  'memory',
  'channel',
  'artifact_group',
  'agent',
  'role',
  'project',
])

// Aceita tanto o envelope unificado `vokia:card` quanto o legado `vokia:artifact`.
const ENTITY_CARD_RE = /<!--\s*vokia:(card|artifact):(\{[\s\S]*?\})\s*-->/g

function normalizeCard(markerKind: string, parsed: Record<string, unknown>): EntityCardPayload | null {
  if (typeof parsed.id !== 'string' || typeof parsed.title !== 'string') return null
  const rawType = markerKind === 'artifact' ? 'artifact' : parsed.type
  if (typeof rawType !== 'string' || !VALID_TYPES.has(rawType as EntityCardType)) return null

  return {
    type: rawType as EntityCardType,
    id: parsed.id,
    title: parsed.title,
    kind: typeof parsed.kind === 'string' ? parsed.kind : undefined,
    subtitle: typeof parsed.subtitle === 'string' ? parsed.subtitle : typeof parsed.summary === 'string' ? parsed.summary : undefined,
    excerpt: typeof parsed.excerpt === 'string' ? parsed.excerpt : undefined,
    badge: typeof parsed.badge === 'string' ? parsed.badge : undefined,
    filePath: typeof parsed.filePath === 'string' ? parsed.filePath : null,
    tabCount: typeof parsed.tabCount === 'number' ? parsed.tabCount : undefined,
    meta: Array.isArray(parsed.meta) ? parsed.meta.filter((v): v is string => typeof v === 'string') : undefined,
    targetId: typeof parsed.targetId === 'string' ? parsed.targetId : undefined,
    saved: parsed.saved !== false,
  }
}

export function extractEntityCards(raw: string): { text: string; cards: EntityCardPayload[] } {
  const cards: EntityCardPayload[] = []
  const seen = new Set<string>()
  const cleaned = raw
    .replace(ENTITY_CARD_RE, (match, markerKind: string, jsonStr: string) => {
      try {
        const parsed = JSON.parse(jsonStr) as Record<string, unknown>
        const card = normalizeCard(markerKind, parsed)
        if (card) {
          const key = `${card.type}:${card.id}`
          if (!seen.has(key)) {
            seen.add(key)
            cards.push(card)
          }
          return ''
        }
      } catch {
        // ignora payload malformado
      }
      return match
    })
    .replace(/\n{3,}/g, '\n\n')
    .trim()

  return { text: cleaned, cards }
}
