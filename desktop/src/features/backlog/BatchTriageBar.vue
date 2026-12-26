<script setup lang="ts">
import { Flag } from 'lucide-vue-next'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiButton from '../../ui/UiButton.vue'
import UiIcon from '../../ui/UiIcon.vue'
import { usePopoverMenu } from '../../ui/usePopoverMenu'
import { BATCH_BAR_WRAP_CLASSES } from '../team/bar/barClasses'
import { barStackSlot } from '../team/bar/barStackSlot'
import type { Sprint } from './backlogTypes'

const props = defineProps<{
  selectedCount: number
  queueCount?: number
  batchActive?: boolean
  disabled?: boolean
  milestones?: readonly Sprint[]
}>()

const emit = defineEmits<{
  triage: []
  assignMilestone: [milestoneId: string | null]
  clear: []
}>()

const STACKED_WRAP_CLASSES = 'flex justify-center'
const PILL_CLASSES =
  'pointer-events-auto flex items-center gap-2.5 rounded-full border border-line bg-surface py-1.5 pr-2 pl-3.5 shadow-bar'

const { t } = useI18n()
const barRef = ref<HTMLElement | null>(null)
const milestoneRoot = ref<HTMLElement>()
const milestoneTrigger = ref<HTMLElement>()
const milestoneMenu = usePopoverMenu(milestoneRoot, milestoneTrigger)
let previousFocus: HTMLElement | null = null

const assignableMilestones = computed(() => (props.milestones ?? []).filter((entry) => entry.status !== 'encerrada'))

function pickMilestone(milestoneId: string | null): void {
  milestoneMenu.close()
  emit('assignMilestone', milestoneId)
}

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
          <div v-if="assignableMilestones.length > 0" ref="milestoneRoot" class="relative">
            <button
              ref="milestoneTrigger"
              type="button"
              :disabled="disabled"
              :aria-label="t('backlog.sprints.batchAssignAria')"
              :aria-expanded="milestoneMenu.open.value"
              :class="`inline-flex h-7 cursor-pointer items-center gap-1 rounded-full border border-line bg-surface-2 px-2.5 text-small font-medium text-ink transition-colors hover:bg-hover disabled:cursor-not-allowed disabled:opacity-45 ${INK_FOCUS_CLASSES}`"
              data-testid="batch-milestone-trigger"
              @click="milestoneMenu.toggle"
            >
              <UiIcon :icon="Flag" :size="12" class="text-muted" />
              <span>{{ t('backlog.sprints.batchAssignLabel') }}</span>
            </button>
            <div
              v-if="milestoneMenu.open.value"
              class="absolute bottom-full left-0 z-40 mb-2 flex w-56 flex-col gap-0.5 rounded-md border border-line bg-surface p-1.5 shadow-paper"
            >
              <button
                v-for="entry in assignableMilestones"
                :key="entry.id"
                type="button"
                :class="`flex w-full cursor-pointer items-center justify-between gap-2 rounded-sm px-2 py-1.5 text-left text-caption text-ink hover:bg-hover ${INK_FOCUS_CLASSES}`"
                @click="pickMilestone(entry.id)"
              >
                <span class="truncate">{{ entry.name }}</span>
                <span class="shrink-0 text-tiny text-muted tabular-nums">{{ entry.doneItems }}/{{ entry.totalItems }}</span>
              </button>
              <div class="my-1 border-t border-line" />
              <button
                type="button"
                :class="`flex w-full cursor-pointer items-center rounded-sm px-2 py-1.5 text-left text-caption text-muted hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
                @click="pickMilestone(null)"
              >
                {{ t('backlog.sprints.batchRemoveMilestone') }}
              </button>
            </div>
          </div>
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
