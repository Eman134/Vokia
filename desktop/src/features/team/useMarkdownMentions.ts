import { computed } from 'vue'
import { defineStore } from 'pinia'
import { useArtifacts } from '../artifacts/useArtifacts'
import { useBacklog } from '../backlog/useBacklog'
import { agentIconSvg } from './agentArt'
import type { MentionAgent, MentionArtifact, MentionTask } from './markdown'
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

  const artifactMentions = computed<MentionArtifact[]>(() =>
    artifacts.documents.map((doc) => ({ id: doc.id, title: doc.title, kind: doc.kind })),
  )

  return { agents, taskMentions, artifactMentions }
})
