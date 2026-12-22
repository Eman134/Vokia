<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { COLUMN_LABEL, type BacklogItem } from '../backlog/backlogTypes'
import { SELECTED_ROW_CLASSES } from '../../ui/handDrawn'
import UiSelectionMark from '../../ui/UiSelectionMark.vue'
import ComposerMenuFrame from './ComposerMenuFrame.vue'
import { useMenuActiveScroll } from './bar/useMenuActiveScroll'

const { t } = useI18n()

const props = defineProps<{
  id: string
  tasks: readonly BacklogItem[]
  activeIndex: number
  left: number
}>()

const emit = defineEmits<{
  choose: [task: BacklogItem]
}>()

const containerRef = ref<HTMLElement | null>(null)
useMenuActiveScroll(containerRef, () => props.activeIndex, () => props.tasks.length)
</script>

<template>
  <ComposerMenuFrame
    class="w-[23rem]" :style="{ left: `${left}px` }"
    symbol="#"
    :title="t('team.menus.tasksAria')"
    :count="tasks.length"
    :action="t('team.menus.hintLink')"
  >
    <div ref="containerRef" class="max-h-60 overflow-y-auto p-1">
      <ul v-if="tasks.length > 0" :id="id" role="listbox" :aria-label="t('team.menus.tasksAria')" class="flex flex-col gap-0.5">
        <li
          v-for="(task, index) in tasks"
          :id="`${id}-${task.id}`"
          :key="task.id"
          role="option"
          :aria-selected="index === activeIndex"
          :class="[
            'flex cursor-pointer items-center gap-2 rounded-sm px-2 py-1.5 transition-colors duration-100',
            index === activeIndex ? SELECTED_ROW_CLASSES : 'text-ink hover:bg-surface-2',
          ]"
          @mousedown.prevent
          @click="emit('choose', task)"
        >
          <span class="shrink-0 rounded-sm border border-line bg-paper px-1.5 py-0.5 font-mono text-[10px] font-semibold text-ink">
            {{ task.publicId ?? task.id }}
          </span>
          <span class="min-w-0 flex-1 truncate text-label">{{ task.title }}</span>
          <span v-if="task.column" class="shrink-0 text-[10px] text-faint">
            {{ COLUMN_LABEL[task.column] }}
          </span>
          <UiSelectionMark v-if="index === activeIndex" />
        </li>
      </ul>
      <p v-else class="px-2.5 py-3 text-center text-caption text-muted">{{ t('team.menus.noTasks') }}</p>
    </div>
  </ComposerMenuFrame>
</template>
