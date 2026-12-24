import { t } from '../../../i18n'
import type { SearchHit, SearchKind } from '../searchApi'
import type { PaletteItem } from './paletteTypes'

const USER_SENDER = 'user'
const ARTIFACT_KIND_KEYS: Record<string, string> = {
  plano: 'search.artifactKinds.plan',
  documento: 'search.artifactKinds.document',
  especificacao: 'search.artifactKinds.spec',
  checklist: 'search.artifactKinds.checklist',
  arquitetura: 'search.artifactKinds.architecture',
  decisao: 'search.artifactKinds.decision',
  link: 'search.artifactKinds.link',
}
const PLAN_ARTIFACT_KIND = 'plano'

export interface HitContext {
  selectedProjectId: number | null
  nameOf: (agentId: string) => string
}

type HitMapper = (hit: SearchHit, context: HitContext) => PaletteItem | null

function artifactBadge(kind: string | undefined): string {
  const key = ARTIFACT_KIND_KEYS[kind ?? '']
  return key ? t(key) : t('search.artifactKinds.default')
}

function shared(hit: SearchHit): Pick<PaletteItem, 'title' | 'subtitle' | 'snippet' | 'projectName'> {
  return { title: hit.title, subtitle: hit.subtitle, snippet: hit.snippet, projectName: hit.projectName }
}

function participantLabel(agentId: string, context: HitContext): string {
  return agentId === USER_SENDER ? t('backlog.origin.usuario') : context.nameOf(agentId)
}

function messageSubtitle(hit: SearchHit, sender: string, context: HitContext): string {
  const senderLabel = participantLabel(sender, context)
  const route = hit.toAgent ? `${senderLabel} → ${participantLabel(hit.toAgent, context)}` : senderLabel
  return [route, hit.itemId].filter(Boolean).join(' · ')
}

const MAPPERS: Record<SearchKind, HitMapper> = {
  projects: (hit, context) => {
    const projectId = hit.projectId ?? Number(hit.id)
    if (!Number.isFinite(projectId)) return null
    const badge = context.selectedProjectId === projectId ? t('search.badges.activeProject') : t('search.badges.project')
    return { ...shared(hit), projectName: undefined, key: `project:${projectId}`, group: 'projects', badge, target: { kind: 'project', projectId } }
  },
  agents: (hit) => ({ ...shared(hit), projectName: undefined, key: `agent:${hit.id}`, group: 'agents', badge: t('search.badges.agent'), target: { kind: 'agent', agentId: hit.id } }),
  cards: (hit) =>
    hit.projectId === undefined
      ? null
      : { ...shared(hit), key: `card:${hit.projectId}:${hit.id}`, group: 'cards', badge: hit.column ?? t('search.badges.card'), target: { kind: 'card', projectId: hit.projectId, itemId: hit.itemId ?? hit.id } },
  plans: (hit) =>
    hit.projectId === undefined || !hit.itemId
      ? null
      : { ...shared(hit), key: `plan:${hit.projectId}:${hit.id}`, group: 'artifacts', badge: artifactBadge(PLAN_ARTIFACT_KIND), target: { kind: 'plan', projectId: hit.projectId, itemId: hit.itemId } },
  artifacts: (hit) =>
    hit.projectId === undefined
      ? null
      : { ...shared(hit), key: `artifact:${hit.projectId}:${hit.id}`, group: 'artifacts', badge: artifactBadge(hit.artifactKind), target: { kind: 'artifact', projectId: hit.projectId, artifactId: hit.id } },
  memories: (hit) => ({ ...shared(hit), key: `memory:${hit.projectId ?? 0}:${hit.id}`, group: 'memories', badge: t('search.badges.memory'), target: { kind: 'memory', text: hit.title } }),
  messages: (hit, context) => {
    if (hit.projectId === undefined) return null
    const sender = hit.fromAgent ?? USER_SENDER
    return {
      ...shared(hit),
      key: `message:${hit.projectId}:${hit.id}`,
      group: 'messages',
      badge: t('search.badges.message'),
      subtitle: messageSubtitle(hit, sender, context),
      target: { kind: 'message', projectId: hit.projectId, timestamp: hit.timestamp ?? 0, fromAgent: sender, text: hit.title, channelId: hit.channelId, itemId: hit.itemId },
    }
  },
}

export function mapBackendHits(hits: readonly SearchHit[] | undefined, context: HitContext): PaletteItem[] {
  return (hits ?? []).map((hit) => MAPPERS[hit.kind](hit, context)).filter((item): item is PaletteItem => item !== null)
}
