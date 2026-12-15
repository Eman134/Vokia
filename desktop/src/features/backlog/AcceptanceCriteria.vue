<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import UiIcon from '../../ui/UiIcon.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { DEFAULT_JITTER, sketchCheck } from '../../ui/sketch/sketchPath'
import type { BacklogCriterion } from './backlogTypes'

defineProps<{
  criteria: readonly BacklogCriterion[]
  title?: string
}>()

const { t } = useI18n()

const emit = defineEmits<{
  toggle: [id: string]
}>()

const CHECK_BOX = 16
const CHECK_SEED = 7
const CHECK_PATH = sketchCheck(CHECK_BOX, CHECK_BOX, CHECK_SEED, DEFAULT_JITTER)
const ITEM_BUTTON_CLASSES = `flex w-full cursor-pointer items-start gap-2.5 rounded-md px-1 py-1 text-left ${INK_FOCUS_CLASSES}`
const BOX_CLASSES = 'mt-0.5 flex size-4.25 shrink-0 items-center justify-center rounded-sm border bg-surface'
const BOX_CHECKED_CLASSES = 'border-ink-pen text-ink-pen'
const BOX_UNCHECKED_CLASSES = 'border-graphite'
</script>

<template>
  <section data-testid="acceptance-criteria">
    <h3 class="mb-1.5 text-label font-semibold text-ink">{{ title ?? t('backlog.plan.acceptanceCriteriaDefault') }}</h3>
    <ul class="flex flex-col gap-1">
      <li v-for="criterion in criteria" :key="criterion.id">
        <button
          type="button"
          role="checkbox"
          :aria-checked="criterion.done"
          :class="ITEM_BUTTON_CLASSES"
          @click="emit('toggle', criterion.id)"
        >
          <span aria-hidden="true" :class="[BOX_CLASSES, criterion.done ? BOX_CHECKED_CLASSES : criterion.blocked ? 'border-warn bg-warn-soft text-warn-text font-bold' : BOX_UNCHECKED_CLASSES]">
            <UiIcon v-if="criterion.done" :path="CHECK_PATH" :size="CHECK_BOX" />
            <span v-else-if="criterion.blocked" class="text-[11px] leading-none">!</span>
          </span>
          <span class="min-w-0 flex-1 wrap-break-word text-control">
            <span :class="criterion.done ? 'text-muted line-through decoration-ink-pen/60' : 'text-ink'">
              {{ criterion.text }}
            </span>
            <span
              v-if="criterion.blocked"
              class="ml-1.5 inline-flex items-center rounded-sm bg-warn-soft px-1.5 py-0.5 text-[10px] font-semibold text-warn-text"
            >
              {{ t('taskCard.criterionBlocked') }}
            </span>
            <span v-if="criterion.blocked && criterion.blockedReason" class="mt-0.5 block text-tiny text-muted">
              {{ criterion.blockedReason }}
            </span>
          </span>
        </button>
      </li>
    </ul>
  </section>
</template>
