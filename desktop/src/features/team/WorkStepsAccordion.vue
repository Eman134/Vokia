<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Agent, TurnActivity } from './events'
import { listTurnWorkSteps, type HistoryWorkStepEntry } from './teamApi'
import {
  formatWorkStepDisplay,
  parseWorkStepsBlock,
  pickClosestWorkStepEntry,
  workStepsFromActivity,
  type FormattedWorkStep,
} from './workStepsFormat'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiSkeleton from '../../ui/UiSkeleton.vue'

const MAX_INLINE_DOTS = 8

const STEP_ICON_PATHS: Readonly<Record<FormattedWorkStep['icon'], string>> = {
  command: 'M5 7l5 5-5 5 M12 19h7',
  edit: 'M4 20h4L19 9l-4-4L4 16z',
  search: 'M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14z M20 20l-4-4',
  provider: 'M9 3v5 M15 3v5 M6 8h12v4a6 6 0 0 1-12 0z M12 18v3',
  app: 'M4 4h16v16H4z M9 9h6v6H9z',
  web: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z M3 12h18',
  other: 'M12 4v16 M4 12h16',
}

const props = defineProps<{
  projectId: number | null
  agent: Agent
  cardId?: string
  activity?: TurnActivity
  provider?: string
  isFallback?: boolean
  messageTime?: number
}>()

const TOGGLE_CLASSES = `flex w-fit cursor-pointer items-center gap-1.5 rounded-sm text-left text-caption text-muted transition-colors hover:text-ink ${INK_FOCUS_CLASSES}`
const PANEL_CLASSES =
  'mt-1 flex min-w-0 max-w-full flex-col gap-1.5 rounded-md border border-line bg-surface-2/60 px-2.5 py-2 text-meta text-ink'
const BADGE_HANDOFF_CLASSES = 'rounded-sm bg-accent-soft px-1.5 py-0.5 text-tiny font-medium text-accent'
const BADGE_OMITTED_CLASSES = 'rounded-sm bg-warn-soft px-1.5 py-0.5 text-tiny font-medium text-warn-text'
const STEP_ITEM_CLASSES = 'flex min-w-0 items-center gap-1.5 text-meta leading-note text-ink'
const MODAL_BACKDROP_CLASSES = 'fixed inset-0 z-50 flex items-center justify-center bg-ink/30 p-4'
const MODAL_DIALOG_CLASSES =
  'flex max-h-[80vh] w-full max-w-2xl flex-col gap-3 rounded-lg border border-line bg-surface p-5 shadow-paper outline-none'

const { t } = useI18n()
const open = ref(false)
const hoveredIndex = ref<number | null>(null)
const loading = ref(false)
const loaded = ref(false)
const persistedEntry = ref<HistoryWorkStepEntry | null>(null)
const panelId = useId()

const localParsed = computed(() => workStepsFromActivity(props.activity))
const remoteParsed = computed(() =>
  persistedEntry.value ? parseWorkStepsBlock(persistedEntry.value) : null,
)

const activeSteps = computed(() => {
  if (remoteParsed.value && remoteParsed.value.steps.length > 0) {
    return remoteParsed.value.steps
  }
  return localParsed.value.steps
})

const formattedSteps = computed(() => activeSteps.value.map(formatWorkStepDisplay))
const inlineSteps = computed(() => formattedSteps.value.slice(0, MAX_INLINE_DOTS))
const hiddenInlineCount = computed(() => Math.max(0, formattedSteps.value.length - MAX_INLINE_DOTS))

const omittedCount = computed(
  () => remoteParsed.value?.omittedCount ?? localParsed.value.omittedCount ?? 0,
)

const totalCount = computed(() => {
  if (persistedEntry.value) {
    return Math.max(persistedEntry.value.stepCount, activeSteps.value.length + omittedCount.value)
  }
  return activeSteps.value.length
})

const effectiveProvider = computed(
  () => remoteParsed.value?.provider ?? props.provider,
)

const visible = computed(() => totalCount.value > 0)

const hoveredSummary = computed(() => {
  if (hoveredIndex.value === null) return null
  const step = formattedSteps.value[hoveredIndex.value]
  if (!step) return null
  return step.detail ? `${step.summary} · ${step.detail}` : step.summary
})

const toggleLabel = computed(() => t('team.workSteps.stepCount', { count: totalCount.value }))

const omittedLabel = computed(() => t('team.workSteps.omittedCount', { count: omittedCount.value }))

async function fetchPersistedSteps(): Promise<void> {
  if (loaded.value || loading.value || props.projectId === null) return
  loading.value = true
  try {
    const response = await listTurnWorkSteps({
      projectId: props.projectId,
      agent: props.agent,
      cardId: props.cardId,
      limit: 5,
    })
    persistedEntry.value = pickClosestWorkStepEntry(response.workSteps, props.messageTime) ?? null
    loaded.value = true
  } catch {
    // Falha silenciosa: mantém os passos locais derivados de TurnActivity se existirem.
  } finally {
    loading.value = false
  }
}

const dialogRef = ref<HTMLElement | null>(null)
let previousFocus: HTMLElement | null = null

function close(): void {
  open.value = false
}

function onKeydown(event: KeyboardEvent): void {
  if (event.key === 'Escape' && open.value) {
    event.stopPropagation()
    close()
  }
}

function restoreFocus(): void {
  previousFocus?.focus()
  previousFocus = null
}

watch(open, (isOpen) => {
  if (isOpen) {
    previousFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null
    window.addEventListener('keydown', onKeydown)
    requestAnimationFrame(() => dialogRef.value?.focus())
  } else {
    window.removeEventListener('keydown', onKeydown)
    restoreFocus()
  }
})

async function toggle(): Promise<void> {
  open.value = !open.value
  if (open.value && !loaded.value) {
    await fetchPersistedSteps()
  }
}

onMounted(() => {
  if (props.isFallback && localParsed.value.steps.length === 0 && props.projectId !== null) {
    void fetchPersistedSteps()
  }
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeydown)
  restoreFocus()
})
</script>

<template>
  <div v-if="visible" class="mt-0.5 flex min-w-0 max-w-full flex-col items-start" data-testid="work-steps-accordion">
    <div class="flex min-w-0 max-w-full flex-wrap items-center gap-2 overflow-hidden">
      <button
        type="button"
        :class="TOGGLE_CLASSES"
        :aria-expanded="open"
        :aria-controls="panelId"
        data-testid="work-steps-toggle"
        @click="toggle"
      >
        <span>{{ toggleLabel }}</span>
        <span v-if="isFallback && effectiveProvider" :class="BADGE_HANDOFF_CLASSES" data-testid="work-steps-handoff">
          Handoff · {{ effectiveProvider }}
        </span>
        <span aria-hidden="true">{{ open ? '▾' : '▸' }}</span>
      </button>
      <div
        v-if="inlineSteps.length > 0"
        class="inline-flex min-w-0 max-w-full items-center"
        :aria-label="t('team.workSteps.timelineAria')"
        data-testid="work-steps-inline-timeline"
      >
        <template v-for="(step, idx) in inlineSteps" :key="idx">
          <span v-if="idx > 0" class="h-px w-2 shrink-0 bg-line" aria-hidden="true" />
          <button
            type="button"
            class="grid size-3.5 shrink-0 cursor-pointer place-items-center rounded-full focus-visible:outline-none"
            :title="step.detail ? `${step.summary} · ${step.detail}` : step.summary"
            :aria-label="step.detail ? `${step.summary} · ${step.detail}` : step.summary"
            @mouseenter="hoveredIndex = idx"
            @mouseleave="hoveredIndex = null"
            @focus="hoveredIndex = idx"
            @blur="hoveredIndex = null"
            @click="toggle"
          >
            <span
              class="size-1.5 rounded-full transition-transform duration-150"
              :class="[
                step.failed ? 'bg-danger' : hoveredIndex === idx ? 'scale-150 bg-accent' : 'bg-muted/60 hover:bg-ink',
              ]"
            />
          </button>
        </template>
        <button
          v-if="hiddenInlineCount > 0"
          type="button"
          class="ml-1 shrink-0 cursor-pointer rounded-sm px-1 text-tiny font-semibold text-muted hover:bg-surface-2 hover:text-ink"
          :title="t('team.workSteps.moreSteps', { count: hiddenInlineCount })"
          data-testid="work-steps-more-dots"
          @click="toggle"
        >
          …
        </button>
      </div>
      <span
        v-if="hoveredSummary"
        class="min-w-0 max-w-80 truncate rounded-sm bg-surface-2 px-1.5 py-0.5 text-tiny text-ink"
        data-testid="work-steps-hover-summary"
      >
        {{ hoveredSummary }}
      </span>
    </div>
    <Teleport to="body">
      <div
        v-if="open"
        :class="MODAL_BACKDROP_CLASSES"
        @mousedown.self="close"
      >
        <div
          ref="dialogRef"
          :id="panelId"
          role="dialog"
          aria-modal="true"
          :aria-label="toggleLabel"
          tabindex="-1"
          :class="MODAL_DIALOG_CLASSES"
          data-testid="work-steps-panel"
        >
          <header class="flex items-center justify-between gap-3">
            <div class="flex min-w-0 items-center gap-2">
              <h2 class="text-title font-semibold text-ink">{{ toggleLabel }}</h2>
              <span v-if="isFallback && effectiveProvider" :class="BADGE_HANDOFF_CLASSES" data-testid="work-steps-handoff">
                Handoff · {{ effectiveProvider }}
              </span>
            </div>
            <button
              type="button"
              class="inline-flex size-7 cursor-pointer items-center justify-center rounded-md text-muted hover:bg-hover hover:text-ink"
              :aria-label="t('common.close')"
              @click="close"
            >
              ×
            </button>
          </header>
          <div :class="PANEL_CLASSES" class="mt-0 flex-1 overflow-y-auto">
            <div v-if="omittedCount > 0 || (isFallback && effectiveProvider)" class="flex flex-wrap items-center gap-1.5">
              <span v-if="omittedCount > 0" :class="BADGE_OMITTED_CLASSES" data-testid="work-steps-omitted">
                {{ omittedLabel }}
              </span>
              <span v-if="isFallback && effectiveProvider" class="text-tiny text-muted">
                {{ t('team.workSteps.provider', { provider: effectiveProvider }) }}
              </span>
            </div>
            <UiSkeleton v-if="loading && activeSteps.length === 0" type="list-item" :count="3" />
            <ul v-else class="flex min-w-0 flex-col gap-1">
              <li
                v-for="(step, idx) in formattedSteps"
                :key="idx"
                :class="[STEP_ITEM_CLASSES, step.failed && 'text-danger']"
                data-testid="work-steps-item"
              >
                <svg
                  class="size-3.5 shrink-0 fill-none stroke-current stroke-2"
                  viewBox="0 0 24 24"
                  aria-hidden="true"
                >
                  <path :d="STEP_ICON_PATHS[step.icon]" stroke-linecap="round" stroke-linejoin="round" />
                </svg>
                <span class="shrink-0 font-medium">{{ step.summary }}</span>
                <span
                  v-if="step.detail"
                  class="min-w-0 truncate rounded-sm bg-surface px-1.5 py-0.5 font-mono text-tiny text-muted"
                  :title="step.detail"
                >
                  {{ step.detail }}
                </span>
              </li>
            </ul>
          </div>
        </div>
      </div>
    </Teleport>
  </div>
</template>
