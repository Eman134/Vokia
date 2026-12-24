import { computed } from 'vue'
import { defineStore } from 'pinia'
import { planArtifactId } from '../artifacts/artifactApi'
import { useArtifacts } from '../artifacts/useArtifacts'
import { useBacklog } from '../backlog/useBacklog'
import { agentIconSvg } from './agentArt'
import type { MentionAgent, MentionArtifact, MentionArtifactGroup, MentionTask } from './markdownMentions'
import { useRoster } from './useRoster'

const MENTION_ICON_SIZE = 14

export const useMarkdownMentions = defineStore('markdownMentions', () => {
  const roster = useRoster()
  const backlog = useBacklog()
  const artifacts = useArtifacts()

  const agents = computed<MentionAgent[]>(() =>
    roster.agents.map((agent) => ({ id: agent.id, name: agent.name, icon: agentIconSvg(agent.id, MENTION_ICON_SIZE) })),
  )

  const taskMentions = computed<MentionTask[]>(() =>
    backlog.items.map((item) => ({ id: item.id, publicId: item.publicId, title: item.title })),
  )

  const artifactMentions = computed<MentionArtifact[]>(() => [
    ...artifacts.documents.map((doc) => ({ id: doc.id, title: doc.title, kind: doc.kind })),
    ...backlog.items
      .filter((item) => planArtifactId(item.id) in artifacts.planUpdatedAt)
      .map((item) => ({ id: planArtifactId(item.id), title: item.title, kind: 'plano' })),
  ])

  const artifactGroupMentions = computed<MentionArtifactGroup[]>(() =>
    artifacts.groups.map((group) => ({ id: group.id, name: group.name })),
  )

  return { agents, taskMentions, artifactMentions, artifactGroupMentions }
})
