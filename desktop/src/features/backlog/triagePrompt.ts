import type { OrchestrationSnapshot, OrchLayer } from '../orchestration/orchestrationTypes'
import type { AgentProfile } from '../team/teamApi'
import type { BacklogItem } from './backlogTypes'
import type { Role } from '../agents/rolesApi'
import { t } from '../../i18n'
import { planProtocolHint, userRequestParagraphs } from './planProposal'

const DETAIL_INDENT = '    '

function prompt(key: string, values: Record<string, string> = {}): string {
  return t(`backlog.triagePrompts.${key}`, values)
}

function memberLabel(profile: AgentProfile | undefined, agentId: string, layer: OrchLayer | undefined): string {
  const layerText = layer ? prompt('layer', { name: layer.name, kind: layer.kind }) : prompt('unknownLayer')
  const role = profile?.role ? prompt('role', { role: profile.role }) : ''
  return prompt('member', { name: profile?.name ?? agentId, id: agentId, layer: layerText, role })
}

function instructionLines(label: string, text: string | undefined): string[] {
  const trimmed = text?.trim()
  return trimmed ? [`${DETAIL_INDENT}${label}: ${trimmed}`] : []
}

function roleLines(agents: readonly AgentProfile[], roles: readonly Role[]): string[] {
  const used = new Set(agents.map((agent) => agent.role))
  return roles
    .filter((role) => used.has(role.name))
    .flatMap((role) => {
      const text = [role.description, role.instructions].map((part) => part.trim()).filter(Boolean).join(' ')
      return text ? [`- ${role.name}: ${text}`] : []
    })
}

export function buildTriagePrompt(
  item: BacklogItem,
  snapshot: OrchestrationSnapshot,
  agents: readonly AgentProfile[],
  roles: readonly Role[],
  planned = false,
): string {
  const layerOf = (layerId: string): OrchLayer | undefined => snapshot.layers.find((layer) => layer.id === layerId)
  const profileOf = (agentId: string): AgentProfile | undefined => agents.find((agent) => agent.id === agentId)
  const teamLines = snapshot.teams.flatMap((team) => {
    const members = snapshot.placements
      .filter((placement) => placement.teamId === team.id)
      .flatMap((placement) => {
        const profile = profileOf(placement.agentId)
        const layer = layerOf(placement.layerId)
        return [
          `  - ${memberLabel(profile, placement.agentId, layer)}`,
          ...instructionLines(prompt('agentInstructions'), profile?.extraInstructions),
          ...instructionLines(prompt('layerInstructions'), layer?.instructions),
          ...instructionLines(prompt('placementInstructions'), placement.instructions),
        ]
      })
    return [`- ${team.name}:`, ...instructionLines(prompt('flowInstructions'), team.instructions), ...(members.length ? members : [`  ${prompt('emptyTeam')}`])]
  })
  const flowLines = snapshot.teams.flatMap((team) => {
    const layers = snapshot.layers
      .filter((layer) => snapshot.placements.some((placement) => placement.teamId === team.id && placement.layerId === layer.id))
      .sort((a, b) => a.position - b.position)
      .map((layer) => layer.name)
    const nodeLabel = (node: string): string => profileOf(node)?.name ?? node
    const edges = snapshot.edges
      .filter((edge) => edge.teamId === team.id)
      .sort((a, b) => a.position - b.position)
      .map((edge) => `${nodeLabel(edge.fromNode)}→${nodeLabel(edge.toNode)} (${edge.syncMode}, ${edge.whenEvent})`)
    const leader = team.leaderAgent === null ? prompt('noLeader') : prompt('leader', { name: profileOf(team.leaderAgent)?.name ?? team.leaderAgent })
    return [prompt('flowLine', { team: team.name, leader, layers: layers.join(' → ') || prompt('emptyTeam'), edges: edges.join('; ') || prompt('noFlow') })]
  })
  const placedIds = new Set(snapshot.placements.map((placement) => placement.agentId))
  const unplaced = agents.filter((agent) => !placedIds.has(agent.id))
  const unplacedLine = unplaced.length
    ? [`- ${prompt('unplaced')}: ${unplaced.map((agent) => `${agent.name} (${agent.id})`).join('; ')}`]
    : []
  const roleSection = roleLines(agents, roles)
  const rolesBlock = roleSection.length ? ['', prompt('rolesHeading'), ...roleSection] : []
  const description = item.description ? [item.description] : []
  const styleKey = item.executionStyle === 'solo' ? 'styleSolo' : item.executionStyle === 'team' ? 'styleTeam' : 'styleAuto'
  const planRules = planned
    ? [prompt('planned')]
    : [prompt('fastPath'), prompt('savePlan', { protocol: planProtocolHint() })]
  return [
    prompt('title', { id: item.id, title: item.title }),
    ...userRequestParagraphs(item),
    ...description,
    '',
    prompt('intro'),
    prompt('assign', { id: item.id }),
    prompt('delegate'),
    prompt(styleKey),
    ...planRules,
    prompt('noDecisions'),
    prompt('publicId'),
    '',
    prompt('flows'),
    ...teamLines,
    ...unplacedLine,
    ...rolesBlock,
    '',
    prompt('flowHeading'),
    ...flowLines,
    ...(planned ? [] : [prompt('stageRule')]),
  ].join('\n')
}
