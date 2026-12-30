<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiStateGlyph from '../../../ui/UiStateGlyph.vue'
import { DEFAULT_JITTER, sketchEllipse } from '../../../ui/sketch/sketchPath'
import { usePanelTab } from '../../panel/usePanelTab'
import { MAX_PERCENT } from '../../usage/usagePlans'
import { useGlobalWork } from '../../workHub/now/useGlobalWork'
import { turnsByAgent, visualOfTurn } from '../activeTurnsModel'
import { formatVisualStateText, isActionRequiredVisualState } from '../agentVisualState'
import { announcementTextOf, withAgentName } from '../agentVisualText'
import AgentPortrait from '../AgentPortrait.vue'
import { flowLabel } from '../flowSteps'
import { useActiveTurns } from '../useActiveTurns'
import { useFlow } from '../useFlow'
import { useTeamStatus } from '../useTeamStatus'
import VokiaDecisionRing from './VokiaDecisionRing.vue'
import WorkingThreads from './WorkingThreads.vue'

const MAX_PARALLEL_AVATARS = 4
const PRIMARY_GLYPH_SIZE = 16
const MEMBER_GLYPH_SIZE = 13

const props = defineProps<{
  expanded: boolean
  collapsing: boolean
  hasDraft?: boolean
  decisionScore?: number | null
  decisionThinking?: boolean
  decisionSuggestion?: string | null
}>()

const emit = defineEmits<{ openWork: [opener: HTMLElement] }>()

const { t } = useI18n()
const activeTurns = useActiveTurns()
const work = useGlobalWork()

const avatars = ref<HTMLElement>()

const RING_BOX = 32
const RING_CENTER = RING_BOX / 2
const RING_RADIUS = 13
const RING_STROKE = 2.5
const RING_OFFSET = RING_CENTER - RING_RADIUS
const RING_SEED = 5
const RING_PATH = sketchEllipse(RING_RADIUS * 2, RING_RADIUS * 2, RING_SEED, DEFAULT_JITTER)
const PATH_LENGTH = MAX_PERCENT
const SEGMENT_COUNT = 4

const flow = useFlow()
const statusStore = useTeamStatus()
const panelTab = usePanelTab()

const needsYou = computed(() => !flow.active && statusStore.status === 'needs-you')
const showDecisionRing = computed(
  () =>
    Boolean(props.hasDraft || props.decisionThinking || props.decisionScore != null) &&
    !flow.active &&
    statusStore.status !== 'working' &&
    !needsYou.value,
)
const clampedScore = computed(() => {
  if (props.decisionScore == null) return 0
  return Math.max(0, Math.min(SEGMENT_COUNT, Math.round(props.decisionScore)))
})

const flowDashArray = computed(() => `${flow.progress * PATH_LENGTH} ${PATH_LENGTH}`)
const stepTitle = computed(() =>
  flow.active ? t('team.statusRing.flowStep', { step: flow.step, total: flow.total, name: flow.names[flow.step - 1] }) : '',
)

// Todos os projetos e threads livres: a mesma fonte do glifo e do texto da barra.
const members = computed(() => turnsByAgent(activeTurns.turns))
const isParallel = computed(() => members.value.length >= 2)
const visibleParallelAgents = computed(() => members.value.slice(-MAX_PARALLEL_AVATARS))
const extraParallelCount = computed(() => Math.max(0, members.value.length - MAX_PARALLEL_AVATARS))

const parallelTooltip = computed(() =>
  members.value
    .map((turn) => {
      const visual = visualOfTurn(turn)
      return withAgentName(turn.agentName, visual, turn.stepLabel || formatVisualStateText(visual, t), ': ')
    })
    .join('\n'),
)

// A aba Agora só lista o projeto aberto; com trabalho fora dele, abre a lista global.
function openNowPanel(): void {
  if (!isParallel.value) return
  if (work.runningElsewhere > 0 && avatars.value) emit('openWork', avatars.value)
  else panelTab.openOn('agora')
}

const statusLabel = computed(() => (flow.flow === null ? statusStore.statusText : flowLabel(flow.flow)))
const ringTitle = computed(() => {
  if (isParallel.value) return parallelTooltip.value
  if (showDecisionRing.value && props.decisionScore != null) {
    const hint = props.decisionSuggestion || t('team.decisionBadge.clearPrompt')
    return `Vokia Decision · ${clampedScore.value}/${SEGMENT_COUNT} · ${hint}`
  }
  return statusLabel.value
})

const actionAnnouncement = computed(() => {
  if (flow.active) return ''
  // Sem a contagem regressiva do limite, que faria o aviso se repetir.
  if (statusStore.limitExhausted) return formatVisualStateText(statusStore.visual, t)
  if (statusStore.status !== 'working') {
    return isActionRequiredVisualState(statusStore.visual) ? statusStore.statusText : ''
  }
  const urgent = members.value.find((turn) => isActionRequiredVisualState(visualOfTurn(turn)))
  return urgent ? announcementTextOf(visualOfTurn(urgent), urgent.agentName, t) : ''
})
</script>

<template>
  <span
    ref="avatars"
    class="inline-flex shrink-0 items-center"
    :class="isParallel ? 'cursor-pointer transition-opacity hover:opacity-85' : undefined"
    :role="isParallel ? 'button' : undefined"
    :tabindex="isParallel ? 0 : undefined"
    :aria-label="isParallel ? t('team.statusRing.openNowTab') : undefined"
    :title="ringTitle"
    @click.stop="openNowPanel"
    @keydown.enter.stop="openNowPanel"
    @keydown.space.prevent.stop="openNowPanel"
  >
    <span
      v-if="!isParallel"
      class="relative inline-flex shrink-0 items-center justify-center"
      :class="showDecisionRing || flow.active ? 'size-7.5' : 'size-5'"
      data-testid="status-ring-circle"
    >
      <VokiaDecisionRing
        v-if="showDecisionRing"
        :score="clampedScore"
        :has-score="decisionScore != null"
        :thinking="decisionThinking"
      />
      <svg
        v-else-if="flow.active"
        class="size-full shrink-0"
        :viewBox="`0 0 ${RING_BOX} ${RING_BOX}`"
        fill="none"
        :stroke-width="RING_STROKE"
        aria-hidden="true"
      >
        <g :transform="`translate(${RING_OFFSET} ${RING_OFFSET})`">
          <path :d="RING_PATH" class="stroke-line" />
          <path
            :d="RING_PATH"
            :class="statusStore.ring"
            :pathLength="PATH_LENGTH"
            stroke-linecap="round"
            :stroke-dasharray="flowDashArray"
          />
        </g>
      </svg>
      <UiStateGlyph
        v-else
        :state="statusStore.visual.glyph"
        :tone="statusStore.visual.tone"
        :still="statusStore.visual.still"
        :wait-done="statusStore.visual.waitDone"
        :wait-total="statusStore.visual.waitTotal"
        :size="PRIMARY_GLYPH_SIZE"
        data-testid="status-ring-glyph"
      />
    </span>
    <span v-else data-testid="agent-dash" class="flex shrink-0 items-center">
      <span
        v-if="extraParallelCount > 0"
        class="mr-1 inline-flex h-5 items-center rounded-full bg-surface-2 px-1.5 text-tiny font-semibold text-muted"
      >
        +{{ extraParallelCount }}
      </span>
      <span class="flex items-center -space-x-1.5">
        <span
          v-for="(turn, idx) in visibleParallelAgents"
          :key="turn.agentId"
          class="relative inline-flex rounded-full bg-surface ring-2 ring-surface transition-transform duration-150 hover:z-20"
          :style="{ zIndex: idx + 1 }"
        >
          <AgentPortrait :who="turn.agentId" :size="22" />
          <span
            class="absolute -right-1 -bottom-1 inline-flex items-center justify-center rounded-full bg-surface p-0.5 ring-1 ring-surface"
            aria-hidden="true"
          >
            <UiStateGlyph
              :state="visualOfTurn(turn).glyph"
              :tone="visualOfTurn(turn).tone"
              :still="visualOfTurn(turn).still"
              :wait-done="visualOfTurn(turn).waitDone"
              :wait-total="visualOfTurn(turn).waitTotal"
              :size="MEMBER_GLYPH_SIZE"
            />
          </span>
        </span>
      </span>
    </span>
  </span>
  <span v-if="!expanded || flow.active" class="flex min-w-0 flex-col" :class="[!expanded && 'pr-2', flow.active && 'max-w-56 max-lg:max-w-44 max-md:hidden']">
    <span
      v-if="isParallel"
      class="flex min-w-0 cursor-pointer items-center gap-1"
      :title="parallelTooltip"
      @click.stop="openNowPanel"
    >
      <WorkingThreads />
    </span>
    <span
      v-else
      class="inline-flex min-w-0 items-center gap-1 text-label font-semibold"
      :class="[
        statusStore.limitExhausted
          ? 'text-warn-text'
          : statusStore.status === 'working' || statusStore.status === 'needs-you'
            ? 'text-ink'
            : 'text-muted',
        collapsing ? 'overflow-hidden whitespace-nowrap' : 'truncate',
      ]"
      :title="statusLabel"
    >
      <span class="truncate">{{ statusLabel }}</span>
    </span>
    <span
      v-if="flow.active"
      class="text-meta text-muted max-lg:hidden"
      :class="collapsing ? 'overflow-hidden whitespace-nowrap' : 'truncate'"
      :title="stepTitle"
      >{{ stepTitle }}</span
    >
  </span>
  <span class="sr-only" aria-live="polite">{{ actionAnnouncement }}</span>
</template>
