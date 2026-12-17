<script setup lang="ts">
import { computed, ref, toRef } from 'vue'
import { useI18n } from 'vue-i18n'
import ActivityRow from '../ActivityRow.vue'
import AgentPortrait from '../AgentPortrait.vue'
import type { VokiaMessage } from '../events'
import MarkdownText from '../MarkdownText.vue'
import TurnCheckpointAction from '../TurnCheckpointAction.vue'
import { DEFAULT_JITTER, sketchArrow } from '../../../ui/sketch/sketchPath'
import { exchangeBadge, exchangeHeadline, formatExchangeText } from './exchangeText'
import FallbackBadge from './FallbackBadge.vue'
import MessageActions from './MessageActions.vue'
import { messagePlanOf } from './messagePlan'
import { AVATAR_SIZE } from './messageStyle'
import MessageUsageMeta from './MessageUsageMeta.vue'
import MessageWorkLog from './MessageWorkLog.vue'
import { useExchangeOverflow } from './useExchangeOverflow'
import { useMessageMeta } from './useMessageMeta'
import { useProtocolRow } from './useProtocolRow'

const props = defineProps<{ message: VokiaMessage }>()
const emit = defineEmits<{ graph: [] }>()

const ARROW_WIDTH = 40
const ARROW_HEIGHT = 14
const ARROW_MARGIN = 2
const ARROW_SEED = 9
const ARROW_STROKE = 1.4
const ARROW_PATH = sketchArrow(ARROW_MARGIN, ARROW_HEIGHT / 2, ARROW_WIDTH - ARROW_MARGIN, ARROW_HEIGHT / 2, ARROW_SEED, DEFAULT_JITTER)
const EXCHANGE_TEXT_CLASSES = 'max-w-full sm:max-w-xl text-left text-caption text-ink'
const EXCHANGE_BUBBLE_CLASSES =
  'w-fit max-w-full sm:max-w-xl rounded-md border border-line bg-surface-2/60 px-2.5 py-1 text-left text-caption text-ink'
const SPEAKER_CLASSES = 'flex shrink-0 items-center gap-1.5 text-caption font-semibold text-ink'
const DELEGATION_TOGGLE_CLASSES =
  'inline-flex max-w-full cursor-pointer flex-wrap items-center justify-center gap-x-2 gap-y-1 rounded-md px-2.5 py-1 transition-colors duration-150 hover:bg-hover focus-visible:bg-hover focus-visible:outline-none motion-reduce:transition-none'
const TAG_CLASSES = 'rounded-sm bg-surface px-1.5 py-0.5 font-semibold'
const BODY_EXPANDED_CLASSES = 'mt-1.5 max-h-80 overflow-y-auto border-t border-line/60 pt-2 pr-1 wrap-break-word text-ink/90'
const BODY_COLLAPSED_CLASSES = 'relative wrap-break-word text-muted'
const BODY_COLLAPSED_STYLE = { maxHeight: '4.5rem', overflow: 'hidden' }

const { t } = useI18n()
const message = toRef(props, 'message')
const meta = useMessageMeta(message)
const protocolRow = useProtocolRow(message)
const overflow = useExchangeOverflow(computed(() => props.message.text))
const delegationExpanded = ref(false)
const hasDetails = computed(() => {
  if (messagePlanOf(props.message)) return true
  const activity = props.message.activity
  return Boolean(activity?.thinkingText?.trim()) || (activity?.tools.length ?? 0) > 0
})
</script>

<template>
  <div class="group flex min-w-0 flex-col items-center gap-1.5 text-center" data-testid="agent-exchange">
    <div class="inline-flex max-w-full flex-col items-center gap-1.5">
      <div class="flex min-w-0 flex-wrap items-center justify-center gap-x-2 gap-y-1">
        <button
          type="button"
          :class="DELEGATION_TOGGLE_CLASSES"
          :aria-expanded="delegationExpanded"
          :aria-label="delegationExpanded ? t('team.message.collapseDelegation') : t('team.message.expandDelegation')"
          :title="delegationExpanded ? t('team.message.collapseDelegation') : t('team.message.expandDelegation')"
          data-testid="delegation-toggle"
          @click="delegationExpanded = !delegationExpanded"
        >
          <span :class="SPEAKER_CLASSES">
            <AgentPortrait :who="message.from" :size="AVATAR_SIZE" />
            {{ meta.speakerName(message.from) }}
          </span>
          <svg class="shrink-0 text-muted" :width="ARROW_WIDTH" :height="ARROW_HEIGHT" :viewBox="`0 0 ${ARROW_WIDTH} ${ARROW_HEIGHT}`" fill="none" stroke="currentColor" aria-hidden="true">
            <path :d="ARROW_PATH" :stroke-width="ARROW_STROKE" stroke-linecap="round" stroke-linejoin="round" />
          </svg>
          <span :class="SPEAKER_CLASSES">
            <AgentPortrait :who="message.to" :size="AVATAR_SIZE" />
            {{ meta.speakerName(message.to) }}
          </span>
        </button>
        <template v-if="delegationExpanded">
          <FallbackBadge :message="message" />
          <MessageUsageMeta :message="message" />
          <MessageActions :message="message" :copy-id="false" quote-label-key="team.message.quoteDelegation" @graph="emit('graph')" />
          <TurnCheckpointAction v-if="message.itemId && message.projectId" :project-id="message.projectId" :card-id="message.itemId" :message-time="message.time" />
        </template>
      </div>
      <template v-if="delegationExpanded">
        <ul v-if="protocolRow" :class="[EXCHANGE_TEXT_CLASSES, 'flex min-w-0 flex-col']">
          <ActivityRow :row="protocolRow" />
        </ul>
        <div v-else :class="EXCHANGE_BUBBLE_CLASSES">
        <div class="mb-1 flex flex-wrap items-center gap-1.5 text-tiny">
          <span :class="[TAG_CLASSES, 'text-ink']">{{ exchangeBadge(message.text) }}</span>
          <span v-if="message.itemId" :class="[TAG_CLASSES, 'font-mono text-muted']">{{ message.itemId }}</span>
          <span class="min-w-0 flex-1 truncate font-medium text-ink">{{ exchangeHeadline(message.text) }}</span>
          <button
            v-if="overflow.overflowing.value || overflow.expanded.value"
            type="button"
            class="shrink-0 cursor-pointer text-tiny font-medium text-accent hover:underline"
            @click.stop="overflow.expanded.value = !overflow.expanded.value"
          >
            {{ t(overflow.expanded.value ? 'team.message.collapse' : 'team.message.expand') }}
          </button>
        </div>
        <div :ref="overflow.body" 
          :class="overflow.expanded.value ? BODY_EXPANDED_CLASSES : BODY_COLLAPSED_CLASSES"
          :style="overflow.expanded.value ? undefined : BODY_COLLAPSED_STYLE">
          <MarkdownText :text="formatExchangeText(message.text)" agent-mentions class="text-caption! leading-relaxed" />
          <div
            v-if="!overflow.expanded.value && overflow.overflowing.value"
            aria-hidden="true"
            class="pointer-events-none absolute inset-x-0 bottom-0 h-5 bg-gradient-to-t from-surface-2/90 to-transparent"
          />
        </div>
      </div>
      </template>
    </div>
    <div v-if="delegationExpanded && hasDetails" class="flex w-full flex-col gap-1 text-left">
      <div class="flex flex-wrap items-center gap-x-1.5 gap-y-0.5">
        <span class="flex items-center gap-1.5 text-caption font-semibold text-ink">
          <AgentPortrait :who="message.from" :size="AVATAR_SIZE" />
          {{ meta.speakerName(message.from) }}
        </span>
        <span v-if="meta.role.value" class="text-small text-muted">{{ meta.role.value }}</span>
        <FallbackBadge :message="message" />
        <MessageUsageMeta :message="message" />
      </div>
      <MessageWorkLog :message="message" :work-steps="message.from !== 'user'" />
    </div>
  </div>
</template>
