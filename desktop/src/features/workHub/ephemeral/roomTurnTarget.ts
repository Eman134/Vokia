import { findAgentMentions } from '../../team/agentMentions'
import type { useRoster } from '../../team/useRoster'
import type { EphemeralRoom } from './ephemeralApi'
import type { PendingTurnTarget } from './ephemeralTurnState'

const PROVIDER_LABELS: Record<string, string> = {
  claude: 'Claude',
  codex: 'Codex',
  gemini: 'Gemini',
  opencode: 'OpenCode',
  antigravity: 'Antigravity',
}

export function roomProviderLabel(providerId: string | null): string {
  return PROVIDER_LABELS[providerId ?? 'claude'] ?? PROVIDER_LABELS.claude
}

// Quem responde ao próximo turno da conversa: o @mencionado ou, sem menção, Ember ou o primeiro membro.
export function roomTurnTarget(
  text: string,
  room: EphemeralRoom,
  roster: ReturnType<typeof useRoster>,
): PendingTurnTarget {
  const mentions = findAgentMentions(text, roster.agents)
  if (mentions.length > 0) {
    const m = mentions[0].agent
    return {
      targetAgentId: m.id,
      targetAgentName: m.name,
      providerId: m.cli || room.providerId,
      model: m.model || room.model,
    }
  }
  const member = room.members.find((m) => m.agentId.toLowerCase() === 'ember') ?? room.members[0]
  const targetAgentId = member?.agentId || room.providerId || 'ember'
  return {
    targetAgentId,
    targetAgentName: member?.agentName || roster.nameOf(targetAgentId) || roomProviderLabel(room.providerId),
    providerId: room.providerId,
    model: room.model,
  }
}
