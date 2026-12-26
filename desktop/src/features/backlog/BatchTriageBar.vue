<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import { BATCH_BAR_WRAP_CLASSES } from '../team/bar/barClasses'
import { barStackSlot } from '../team/bar/barStackSlot'

const props = defineProps<{
  selectedCount: number
  queueCount?: number
  batchActive?: boolean
  disabled?: boolean
}>()

const emit = defineEmits<{
  triage: []
  clear: []
}>()

const STACKED_WRAP_CLASSES = 'flex justify-center'
const PILL_CLASSES =
  'pointer-events-auto flex items-center gap-2.5 rounded-full border border-line bg-surface py-1.5 pr-2 pl-3.5 shadow-bar'

const { t } = useI18n()
const barRef = ref<HTMLElement | null>(null)
let previousFocus: HTMLElement | null = null

const isVisible = computed(() => props.selectedCount > 0 || props.batchActive === true)
const countLabel = computed(() => t('backlog.batch.selectedCount', { count: props.selectedCount }))
const triageLabel = computed(() => t('backlog.batch.triageAction', { label: countLabel.value }))
const batchStatusLabel = computed(() => {
  const remaining = props.queueCount ?? 0
  return remaining > 0 ? t('backlog.batch.triagingWithQueue', { count: remaining }) : t('backlog.batch.triaging')
})

function onFocusIn(event: FocusEvent): void {
  const related = event.relatedTarget
  if (related instanceof HTMLElement && !barRef.value?.contains(related)) {
    previousFocus = related
  }
}

function restoreFocusIfInside(): void {
  if (barRef.value?.contains(document.activeElement)) {
    previousFocus?.focus()
  }
  previousFocus = null
}

function onClear(): void {
  restoreFocusIfInside()
  emit('clear')
}

defineExpose({ restoreFocusIfInside })
</script>

<template>
  <Teleport :to="barStackSlot ?? 'body'" :disabled="!barStackSlot">
    <div
      v-if="isVisible"
      ref="barRef"
      :class="barStackSlot ? STACKED_WRAP_CLASSES : BATCH_BAR_WRAP_CLASSES"
      role="region"
      :aria-label="t('backlog.batch.regionAria')"
      data-testid="batch-triage-bar"
      @focusin="onFocusIn"
    >
      <div :class="PILL_CLASSES">
        <template v-if="selectedCount > 0">
          <span class="text-caption font-medium text-ink tabular-nums" data-testid="batch-selected-count">
            {{ countLabel }}
          </span>
          <span v-if="queueCount && queueCount > 0" class="text-meta text-muted tabular-nums">
            {{ t('backlog.batch.inQueue', { count: queueCount }) }}
          </span>
          <UiButton
            variant="primary"
            size="sm"
            class="h-7 rounded-full px-3 text-small font-semibold"
            :disabled="disabled"
            data-testid="batch-triage-submit"
            @press="emit('triage')"
          >
            {{ triageLabel }}
          </UiButton>
          <UiButton
            variant="quiet"
            size="sm"
            class="h-7 rounded-full px-2 text-small"
            :title="t('backlog.batch.clearTitle')"
            :aria-label="t('backlog.batch.clearAria')"
            data-testid="batch-triage-clear"
            @press="onClear"
          >
            {{ t('backlog.batch.clear') }}
          </UiButton>
        </template>
        <span v-else class="pr-1.5 text-caption text-muted tabular-nums" data-testid="batch-triage-status">
          {{ batchStatusLabel }}
        </span>
      </div>
    </div>
  </Teleport>
</template>
