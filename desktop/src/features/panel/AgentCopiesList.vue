<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { GENERAL_CHANNEL_ID, GENERAL_CHANNEL_NAME } from '../channels/channelRouting'
import { useProjects } from '../projects/useProjects'
import { worktreeFolder, type AgentCopy } from '../team/agentCopies'
import { presenceOf } from '../team/agentStateStyle'
import type { Agent } from '../team/events'
import { useAgentCopies } from '../team/useAgentCopies'
import { useFeed } from '../team/useFeed'
import { useRoster } from '../team/useRoster'
import { useWorkHub } from '../workHub/useWorkHub'
import { useAgentControl } from './useAgentControl'

const props = defineProps<{ agent: Agent }>()

const { t } = useI18n()
const agentCopies = useAgentCopies()
const control = useAgentControl()
const feed = useFeed()
const projects = useProjects()
const roster = useRoster()
const workHub = useWorkHub()

const name = computed(() => roster.nameOf(props.agent))
const copies = computed(() =>
  agentCopies.copiesOf(props.agent).map((copy) => ({ copy, presence: presenceOf(feed.stateOf(copy.id), control.isPaused(copy.id)) })),
)

// A cópia não tem conversa própria: leva ao card ou ao canal em que está trabalhando.
function open(copy: AgentCopy): void {
  if (copy.itemId && projects.selected) {
    void workHub.openThread({ projectId: projects.selected.id, itemId: copy.itemId })
    return
  }
  void workHub.openChannel((feed.stateChannel[copy.id] ?? GENERAL_CHANNEL_ID) || GENERAL_CHANNEL_NAME)
}
</script>

<template>
  <ul v-if="copies.length > 0" class="flex flex-col gap-1" :aria-label="t('panel.copiesOf', { name })" data-testid="agent-copies">
    <li v-for="{ copy, presence } in copies" :key="copy.id">
      <button
        type="button"
        :class="`flex w-full min-w-0 cursor-pointer items-center gap-2 rounded-md px-2 py-1 text-left transition-colors hover:bg-hover ${INK_FOCUS_CLASSES}`"
        @click="open(copy)"
      >
        <span class="size-1.5 shrink-0 rounded-full" :class="presence.dot" role="img" :aria-label="presence.label" :title="presence.label" />
        <span class="shrink-0 text-caption font-medium text-ink">{{ name }} {{ copy.number }}</span>
        <span v-if="copy.itemId" class="min-w-0 truncate text-tiny text-muted">
          {{ copy.itemId }}<template v-if="copy.itemTitle"> · {{ copy.itemTitle }}</template>
        </span>
        <span class="ml-auto shrink-0 font-mono text-tiny text-muted">{{ copy.worktreePath ? worktreeFolder(copy.worktreePath) : t('panel.sameFolder') }}</span>
      </button>
    </li>
  </ul>
</template>
