<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { COLUMN_LABEL, type BacklogItem } from '../backlog/backlogTypes'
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
  <div
    class="absolute bottom-full z-40 mb-2 flex w-[23rem] max-w-[calc(100vw-2rem)] flex-col overflow-hidden rounded-md border-[1.5px] border-ink/85 bg-surface shadow-paper"
    :style="{ left: `${left}px` }"
  >
    <div class="flex items-center justify-between border-b border-line bg-paper/80 px-2.5 py-1.5">
      <span class="flex items-center gap-1.5 text-[11px] font-semibold tracking-tight text-ink">
        <span class="grid size-4 place-items-center rounded-sm border border-line bg-surface font-mono text-[10px] font-bold text-ink">#</span>
        <span>{{ t('team.menus.tasksAria') }}</span>
      </span>
      <span class="font-mono text-[10px] text-faint tabular-nums">{{ tasks.length }}</span>
    </div>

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
            index === activeIndex
              ? 'bg-surface-2 text-ink shadow-[inset_2px_0_0_var(--color-ink)]'
              : 'text-ink hover:bg-hover/70',
          ]"
          @mousedown.prevent
          @click="emit('choose', task)"
        >
          <span class="shrink-0 rounded-sm border border-line bg-paper px-1.5 py-0.5 font-mono text-[10px] font-semibold text-ink">
            {{ task.publicId ?? task.id }}
          </span>
          <span class="min-w-0 flex-1 truncate text-label text-ink">{{ task.title }}</span>
          <span v-if="task.column" class="shrink-0 text-[10px] text-faint">
            {{ COLUMN_LABEL[task.column] }}
          </span>
          <kbd
            v-if="index === activeIndex"
            class="shrink-0 rounded-sm border border-line bg-surface px-1 py-0.5 font-mono text-[10px] leading-none text-muted"
            aria-hidden="true"
          >↵</kbd>
        </li>
      </ul>
      <p v-else class="px-2.5 py-3 text-center text-caption text-muted">{{ t('team.menus.noTasks') }}</p>
    </div>

    <div class="flex items-center justify-between border-t border-line bg-paper/70 px-2.5 py-1 text-[10px] text-faint">
      <span class="flex items-center gap-2">
        <span class="inline-flex items-center gap-1"><kbd class="rounded-sm border border-line bg-surface px-1 font-mono leading-4 text-muted">↑↓</kbd> navegar</span>
        <span class="inline-flex items-center gap-1"><kbd class="rounded-sm border border-line bg-surface px-1 font-mono leading-4 text-muted">↵</kbd> vincular</span>
      </span>
      <span class="inline-flex items-center gap-1"><kbd class="rounded-sm border border-line bg-surface px-1 font-mono leading-4 text-muted">esc</kbd> fechar</span>
    </div>
  </div>
</template>
