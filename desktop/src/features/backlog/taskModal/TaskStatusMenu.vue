<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { BADGE_DOT, COLUMN_CHIP } from '../backlogLabels'
import { COLUMN_LABEL, MOVABLE_COLUMNS, type BacklogColumn } from '../backlogTypes'
import { MENU_ITEM_CLASSES, POPOVER_CLASSES } from './taskModalClasses'
import { usePopoverMenu } from '../../../ui/usePopoverMenu'

const TRIGGER_CLASSES =
  'inline-flex cursor-pointer items-center gap-1.5 rounded-sm border border-line bg-surface-2 px-2 py-0.5 text-tiny font-medium text-ink transition-colors hover:bg-hover disabled:cursor-not-allowed disabled:opacity-70'

const props = defineProps<{ column: BacklogColumn; locked: boolean }>()
const emit = defineEmits<{ move: [target: BacklogColumn] }>()

const { t } = useI18n()
const root = ref<HTMLElement>()
const trigger = ref<HTMLButtonElement>()
const menu = usePopoverMenu(root, trigger)

function pick(target: BacklogColumn): void {
  menu.close()
  if (target !== props.column) emit('move', target)
}
</script>

<template>
  <div ref="root" class="relative" @keydown.esc="menu.onEscape">
    <button
      ref="trigger"
      type="button"
      :disabled="locked"
      :aria-expanded="menu.open.value"
      aria-haspopup="menu"
      data-testid="task-status-picker"
      :title="locked ? t('backlog.modal.statusActiveRunTitle') : t('backlog.modal.statusChangeTitle')"
      :class="TRIGGER_CLASSES"
      @click="menu.toggle()"
    >
      <span class="size-2 shrink-0 rounded-full" :class="BADGE_DOT[COLUMN_CHIP[column]?.status ?? 'backlog']" aria-hidden="true" />
      <span>{{ COLUMN_LABEL[column] }}</span>
      <svg v-if="!locked" viewBox="0 0 16 16" class="size-3 text-muted" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="m4.5 6.5 3.5 3.5 3.5-3.5" />
      </svg>
    </button>
    <div v-if="menu.open.value" role="menu" class="w-60" :class="POPOVER_CLASSES">
      <button
        v-for="target in MOVABLE_COLUMNS"
        :key="target"
        type="button"
        role="menuitem"
        :disabled="target === column"
        :class="MENU_ITEM_CLASSES"
        @click="pick(target)"
      >
        <span class="size-2 shrink-0 rounded-full" :class="BADGE_DOT[COLUMN_CHIP[target]?.status ?? 'backlog']" aria-hidden="true" />
        <span class="flex-1">{{ COLUMN_LABEL[target] }}</span>
        <span v-if="target === column" class="text-tiny font-semibold text-accent">{{ t('backlog.modal.statusCurrent') }}</span>
      </button>
    </div>
  </div>
</template>
