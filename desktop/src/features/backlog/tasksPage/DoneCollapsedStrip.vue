<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiHandDivider from '../../../ui/UiHandDivider.vue'
import { COLUMN_LABEL } from '../backlogTypes'
import { DONE_COLUMN } from './boardColumns'
import {
  COLLAPSED_STRIP_CLASSES,
  COLUMN_COUNT_CLASSES,
  COLUMN_DIVIDER_CLASSES,
  STROKE_ICON_ATTRS,
} from './tasksPageClasses'

defineProps<{ count: number; dividerSeed: number | null; dropClasses: string | false }>()
defineEmits<{ expand: [] }>()

const { t } = useI18n()
const expandLabel = computed(() => t('backlog.page.expandColumn', { column: COLUMN_LABEL[DONE_COLUMN] }))
</script>

<template>
  <section
    role="listitem"
    :aria-label="COLUMN_LABEL[DONE_COLUMN]"
    :data-drop-column="DONE_COLUMN"
    data-testid="done-collapsed-strip"
    :class="[COLLAPSED_STRIP_CLASSES, dropClasses]"
  >
    <UiHandDivider v-if="dividerSeed !== null" :seed="dividerSeed" :class="COLUMN_DIVIDER_CLASSES" />
    <button
      type="button"
      class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-md px-2.5 py-2 text-muted transition-colors hover:bg-hover hover:text-ink @[40rem]:flex-col @[40rem]:justify-start @[40rem]:gap-3 @[40rem]:px-1 @[40rem]:py-2.5"
      :aria-label="expandLabel"
      :title="expandLabel"
      @click="$emit('expand')"
    >
      <svg viewBox="0 0 16 16" class="size-3.5 shrink-0" stroke-width="1.6" v-bind="STROKE_ICON_ATTRS">
        <path d="M10 3.5 5.5 8 10 12.5" />
      </svg>
      <span class="font-semibold text-small text-ink @[40rem]:[writing-mode:vertical-rl] @[40rem]:rotate-180">
        {{ COLUMN_LABEL[DONE_COLUMN] }}
      </span>
      <span :class="COLUMN_COUNT_CLASSES">{{ count }}</span>
    </button>
  </section>
</template>
