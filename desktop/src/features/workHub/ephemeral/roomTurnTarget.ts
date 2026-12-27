import { knownProviderLabel } from '../../providers/providerLabels'
import { findAgentMentions } from '../../team/agentMentions'
import type { useRoster } from '../../team/useRoster'
import type { EphemeralRoom } from './ephemeralApi'
import type { PendingTurnTarget } from './ephemeralTurnState'

const DEFAULT_PROVIDER_ID = 'claude'

export function roomProviderLabel(providerId: string | null): string {
  const id = providerId || DEFAULT_PROVIDER_ID
  return knownProviderLabel(id) ?? id
}

export function isDirectProviderRoom(room: Pick<EphemeralRoom, 'members'>): boolean {
  return room.members.length === 0
}

type RosterAgent = ReturnType<typeof useRoster>['agents'][number]

// Espelha resolve_member no backend: a sala só se impõe ao agente principal quando fixou um modelo.
function agentLlm(agent: RosterAgent | undefined, room: EphemeralRoom): Pick<PendingTurnTarget, 'providerId' | 'model'> {
  const roomFixedModel = Boolean(room.model) && agent?.id === room.members[0]?.agentId
  if (!agent?.cli || roomFixedModel) return { providerId: room.providerId, model: room.model }
  return { providerId: agent.cli, model: agent.model }
}

// Quem responde ao próximo turno da conversa: modelo direto quando sem membros, ou @mencionado/Ember/primeiro membro.
export function roomTurnTarget(
  text: string,
  room: EphemeralRoom,
  roster: ReturnType<typeof useRoster>,
): PendingTurnTarget {
  if (isDirectProviderRoom(room)) {
    const providerId = room.providerId || DEFAULT_PROVIDER_ID
    return {
      targetAgentId: providerId,
      targetAgentName: roomProviderLabel(providerId),
      providerId,
      model: room.model,
    }
  }
  const mentions = findAgentMentions(text, roster.agents)
  if (mentions.length > 0) {
    const m = mentions[0].agent
    return {
      targetAgentId: m.id,
      targetAgentName: m.name,
      ...agentLlm(m, room),
    }
  }
  const member = room.members.find((m) => m.agentId.toLowerCase() === 'ember') ?? room.members[0]
  const targetAgentId = member?.agentId || room.providerId || 'ember'
  return {
    targetAgentId,
    targetAgentName: member?.agentName || roster.nameOf(targetAgentId) || roomProviderLabel(room.providerId),
    ...agentLlm(roster.agents.find((agent) => agent.id === targetAgentId), room),
  }
}
