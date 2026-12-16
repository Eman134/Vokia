<script setup lang="ts">
import { ref } from 'vue'
import ActivityRow from './ActivityRow.vue'
import { agentName } from './agents'
import { continuationRow, taskResultRow, type ActivityRowModel } from './activitySummary'
import type { VokiaTaskResult } from './events'
import { permissionResultRow } from './permissionSummary'
import { isBetweenAgents, type FeedEntry } from './timeline'
import UsageLimitFailedNotice from './UsageLimitFailedNotice.vue'
import { isInvalidModelError } from '../agents/invalidModelError'
import UiIcon from '../../ui/UiIcon.vue'
import AgentExchangeMessage from './message/AgentExchangeMessage.vue'
import AgentMessage from './message/AgentMessage.vue'
import InvalidModelDecision from './message/InvalidModelDecision.vue'
import MessageGraphModal from './message/MessageGraphModal.vue'
import { ERROR_ICON_PATH, ICON_SIZE, ROW_LIST_CLASSES } from './message/messageStyle'
import { useTaskResultDetail } from './message/useTaskResultDetail'
import UserMessage from './message/UserMessage.vue'

defineProps<{ entry: FeedEntry }>()

const graphOpen = ref(false)
const taskResultDetail = useTaskResultDetail()

function taskResultLine(entry: VokiaTaskResult): ActivityRowModel {
  return taskResultRow(`task-result-${entry.time}`, entry.objective, entry.concluded, taskResultDetail(entry))
}
</script>

<template>
  <template v-if="entry.type === 'message'">
    <UserMessage v-if="entry.from === 'user'" :message="entry" @graph="graphOpen = true" />
    <AgentExchangeMessage v-else-if="isBetweenAgents(entry)" :message="entry" @graph="graphOpen = true" />
    <AgentMessage v-else :message="entry" @graph="graphOpen = true" />
    <MessageGraphModal v-if="graphOpen" :message="entry" @close="graphOpen = false" />
  </template>
  <InvalidModelDecision v-else-if="entry.type === 'error' && isInvalidModelError(entry.message)" :message="entry.message" />
  <div
    v-else-if="entry.type === 'error'"
    class="flex flex-col gap-2 rounded-md border border-danger/30 bg-danger/5 px-3 py-2 text-caption text-danger"
    data-testid="log-error-entry"
  >
    <div class="flex items-start gap-2">
      <UiIcon class="mt-0.5 shrink-0" :path="ERROR_ICON_PATH" :size="ICON_SIZE" />
      <div class="min-w-0 flex-1 wrap-break-word">
        <p class="opacity-90">{{ entry.message }}</p>
      </div>
    </div>
  </div>
  <UsageLimitFailedNotice v-else-if="entry.type === 'usage-limit-failed'" :entry="entry" />
  <p v-else-if="entry.type === 'notice'" class="text-caption text-muted">{{ entry.text }}</p>
  <ul v-else-if="entry.type === 'task-result'" data-testid="task-result" :class="ROW_LIST_CLASSES">
    <ActivityRow :row="taskResultLine(entry)" />
  </ul>
  <ul v-else-if="entry.type === 'turn-continuation'" data-testid="turn-continuation" :class="ROW_LIST_CLASSES">
    <ActivityRow :row="continuationRow(entry, agentName(entry.agent))" />
  </ul>
  <ul v-else-if="entry.type === 'permission-result'" data-testid="permission-result" :class="ROW_LIST_CLASSES">
    <ActivityRow :row="permissionResultRow(entry)" />
  </ul>
</template>
