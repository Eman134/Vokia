<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { agentName } from '../agents'
import AgentPortrait from '../AgentPortrait.vue'
import type { SentRunCard } from '../conversation/useThreadRunCards'
import { AVATAR_SIZE } from '../message/messageStyle'
import { timeFormatterFor } from '../message/useMessageMeta'
import { useRoster } from '../useRoster'
import type { LinkedArtifact } from './taskCardApi'
import TaskRunCard from './TaskRunCard.vue'
import { updateSentence } from './taskRunSentence'

const props = defineProps<{ sent: SentRunCard; projectId: number }>()
const emit = defineEmits<{ openArtifact: [artifact: LinkedArtifact]; showCurrent: [] }>()

const { locale } = useI18n()
const roster = useRoster()
const agent = computed(() => props.sent.update.agent)
const role = computed(() => roster.profileOf(agent.value)?.role)
const time = computed(() => timeFormatterFor(locale.value).format(props.sent.update.sentAt))
const sentence = computed(() => updateSentence(props.sent.update, props.sent.previous))
</script>

<template>
  <div class="flex min-w-0 items-start gap-1.5" data-testid="task-run-message">
    <span class="mt-0.5 flex shrink-0" aria-hidden="true">
      <AgentPortrait :who="agent" :size="AVATAR_SIZE" />
    </span>
    <div class="flex min-w-0 flex-1 flex-col gap-0.5">
      <div class="flex flex-wrap items-center gap-x-1.5 gap-y-0.5">
        <span class="text-control font-semibold text-ink">{{ agentName(agent) }}</span>
        <span v-if="role" class="text-small text-muted">{{ role }}</span>
        <time class="text-small tabular-nums text-muted">{{ time }}</time>
      </div>
      <p class="max-w-[80ch] wrap-break-word text-body text-ink" data-testid="task-run-sentence">{{ sentence }}</p>
      <TaskRunCard
        class="mt-1.5"
        :sent="sent"
        :project-id="projectId"
        @open-artifact="emit('openArtifact', $event)"
        @show-current="emit('showCurrent')"
      />
    </div>
  </div>
</template>
