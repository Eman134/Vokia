<script setup lang="ts">
import { computed, toRef } from 'vue'
import { useI18n } from 'vue-i18n'
import AgentPortrait from '../AgentPortrait.vue'
import { errorSummary } from '../errorSummary'
import type { VokiaMessage } from '../events'
import TurnCheckpointAction from '../TurnCheckpointAction.vue'
import { useBacklog } from '../../backlog/useBacklog'
import { USAGE_LIMIT_SENTINEL } from '../../usage/usageLimitSentinel'
import UiButton from '../../../ui/UiButton.vue'
import UiHandLine from '../../../ui/UiHandLine.vue'
import UiIcon from '../../../ui/UiIcon.vue'
import AgentMessageBody from './AgentMessageBody.vue'
import AdvisorBadgeLine from './AdvisorBadgeLine.vue'
import FallbackBadge from './FallbackBadge.vue'
import MessageActions from './MessageActions.vue'
import { AVATAR_SIZE, ERROR_ICON_PATH, ICON_SIZE } from './messageStyle'
import MessageUsageMeta from './MessageUsageMeta.vue'
import MessageWorkLog from './MessageWorkLog.vue'
import ProtocolRowLine from './ProtocolRowLine.vue'
import TurnUsageNotices from './TurnUsageNotices.vue'
import { useMessageMeta } from './useMessageMeta'
import { useProtocolRow } from './useProtocolRow'

const props = defineProps<{ message: VokiaMessage }>()
const emit = defineEmits<{ graph: [] }>()

const ERROR_SCRIBBLE_CLASSES = 'pointer-events-none absolute inset-x-0 -bottom-1.5 h-2 w-full text-danger/70'
const AUTHOR_CLASSES = 'text-control font-semibold text-ink'

const { t } = useI18n()
const backlog = useBacklog()
const message = toRef(props, 'message')
const meta = useMessageMeta(message)
const protocolRow = useProtocolRow(message)
const isAgent = computed(() => props.message.from !== 'user')
const showsError = computed(() => isAgent.value && (props.message.isError || props.message.text === USAGE_LIMIT_SENTINEL))
const errorText = computed(() => errorSummary(props.message.text))
</script>

<template>
  <div class="group flex min-w-0 items-start gap-1.5">
    <span class="mt-0.5 flex shrink-0" aria-hidden="true">
      <AgentPortrait :who="message.from" :size="AVATAR_SIZE" />
    </span>
    <div class="flex min-w-0 flex-1 flex-col gap-0.5">
      <AdvisorBadgeLine :message="message" />
      <div class="flex flex-wrap items-center gap-x-1.5 gap-y-0.5">
        <span :class="AUTHOR_CLASSES">{{ meta.speakerName(message.from) }}</span>
        <span v-if="meta.role.value" class="text-small text-muted">{{ meta.role.value }}</span>
        <FallbackBadge :message="message" />
        <MessageUsageMeta :message="message" />
        <MessageActions :message="message" @graph="emit('graph')" />
        <TurnCheckpointAction v-if="message.itemId && message.projectId" :project-id="message.projectId" :card-id="message.itemId" :message-time="message.time" />
      </div>
      <TurnUsageNotices v-if="isAgent" :usage="message.usage" :agent="meta.speakerName(message.from)" />
      <MessageWorkLog :message="message" :work-steps="isAgent && Boolean(message.activity || message.usage?.isFallback)" plan-class="my-1" />
      <div v-if="showsError" class="flex flex-col gap-1" data-testid="agent-error-message">
        <div class="flex items-center gap-2 text-danger">
          <UiIcon class="shrink-0" :path="ERROR_ICON_PATH" :size="ICON_SIZE" />
          <span class="relative wrap-break-word">
            {{ errorText.title }}
            <UiHandLine variant="scribble" :class="ERROR_SCRIBBLE_CLASSES" />
          </span>
        </div>
        <details v-if="errorText.detail !== ''" class="text-tiny text-muted" data-testid="agent-error-details">
          <summary class="cursor-pointer select-none hover:text-ink">{{ t('team.message.viewTechnicalDetail') }}</summary>
          <p class="mt-1 max-h-48 overflow-auto whitespace-pre-wrap wrap-break-word font-mono opacity-85">{{ errorText.detail }}</p>
        </details>
      </div>
      <ProtocolRowLine v-else-if="protocolRow" :row="protocolRow" :item-id="message.itemId" />
      <AgentMessageBody v-else :message="message" />
      <UiButton
        v-if="message.requestProposal"
        class="self-start"
        variant="quiet"
        size="sm"
        :disabled="message.projectId === null || backlog.proposalCreated(message)"
        @press="backlog.createFromProposal(message)"
      >
        {{ t('team.message.turnIntoRequest') }}
      </UiButton>
    </div>
  </div>
</template>
