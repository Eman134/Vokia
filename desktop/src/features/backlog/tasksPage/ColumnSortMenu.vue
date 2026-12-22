<script setup lang="ts">
import UiSelectionMark from '../../../ui/UiSelectionMark.vue'
import { SELECTED_ROW_CLASSES } from '../../../ui/handDrawn'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { usePopoverMenu } from '../../../ui/usePopoverMenu'
import { sortLabel, sortOptions, type ColumnSortKey } from './columnSort'
import { ICON_BUTTON_CLASSES, STROKE_ICON_ATTRS } from './tasksPageClasses'

const props = defineProps<{ columnLabel: string; columnName: string }>()
const sort = defineModel<ColumnSortKey>({ required: true })

const { t } = useI18n()
const root = ref<HTMLElement>()
const trigger = ref<HTMLElement>()
const menu = usePopoverMenu(root, trigger)
const options = computed(() => sortOptions(t))
const title = computed(() => t('backlog.page.sortColumnTitle', { column: props.columnLabel, sort: sortLabel(t, sort.value) }))

function pick(value: ColumnSortKey): void {
  sort.value = value
  menu.close()
}
</script>

<template>
  <div ref="root" class="relative shrink-0" @keydown.escape="menu.onEscape">
    <button
      ref="trigger"
      type="button"
      :class="[ICON_BUTTON_CLASSES, sort !== 'default' && 'text-accent']"
      :title="title"
      :aria-label="t('backlog.page.sortColumnAria', { column: columnLabel })"
      :aria-expanded="menu.open.value"
      :data-testid="`sort-${columnName}`"
      @click="menu.toggle"
    >
      <svg viewBox="0 0 16 16" class="size-3.5" stroke-width="1.5" v-bind="STROKE_ICON_ATTRS">
        <path d="M5 3v10M5 3 2.8 5.2M5 3l2.2 2.2M11 13V3M11 13l-2.2-2.2M11 13l2.2-2.2" />
      </svg>
      <span v-if="sort !== 'default'" class="absolute right-0.5 top-0.5 size-1.5 rounded-full bg-accent" aria-hidden="true" />
    </button>
    <div
      v-if="menu.open.value"
      role="menu"
      class="absolute right-0 top-full z-30 mt-1 flex min-w-36 flex-col gap-0.5 rounded-md border border-line bg-surface p-1 shadow-paper"
    >
      <button
        v-for="option in options"
        :key="option.value"
        type="button"
        role="menuitem"
        class="cursor-pointer rounded-sm px-2.5 py-1.5 text-left text-caption transition-colors hover:bg-surface-2"
        :class="sort === option.value ? SELECTED_ROW_CLASSES : 'text-ink'"
        @click="pick(option.value)"
      >
        {{ option.label }}
        <UiSelectionMark v-if="sort === option.value" />
      </button>
    </div>
  </div>
</template>
