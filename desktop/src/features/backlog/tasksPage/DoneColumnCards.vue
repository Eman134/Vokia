<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { BacklogItem, TaskCardAction } from '../backlogTypes'
import { DONE_RECENT_LIMIT, groupDoneItems } from '../doneGrouping'
import BoardCard from './BoardCard.vue'
import { DONE_COLUMN } from './boardColumns'
import { sortCards, type ColumnSortKey } from './columnSort'
import DropGhost from './DropGhost.vue'
import { GROUP_LABEL_CLASSES, STROKE_ICON_ATTRS } from './tasksPageClasses'
import type { CardDrag } from './useCardDrag'
import type { DoneColumnState } from './useDoneColumn'

const DONE_GHOST_MAX_HEIGHT = 44

const props = defineProps<{ cards: BacklogItem[]; sortKey: ColumnSortKey; drag: CardDrag; done: DoneColumnState }>()
const emit = defineEmits<{ open: [itemId: string]; action: [itemId: string, action: TaskCardAction] }>()

const { t, locale } = useI18n()

// Os grupos por data já vêm na ordem de conclusão; a ordenação escolhida vale dentro de cada grupo.
const grouping = computed(() => {
  const grouped = groupDoneItems(props.cards, Date.now(), props.done.showAll.value)
  if (props.sortKey === 'default') return grouped
  return {
    ...grouped,
    groups: grouped.groups.map((group) => ({ ...group, items: sortCards(group.items, props.sortKey, locale.value) })),
  }
})
const showAllLabel = computed(() =>
  props.done.showAll.value ? t('backlog.page.doneShowLess') : t('backlog.page.doneShowAll', { count: grouping.value.totalCount }),
)
</script>

<template>
  <template v-for="group in grouping.groups" :key="group.key">
    <button
      v-if="group.key === 'older'"
      type="button"
      :class="[GROUP_LABEL_CLASSES, 'mt-1 flex w-full cursor-pointer items-center justify-between gap-1.5 rounded-sm px-1 py-0.5 text-left transition-colors hover:bg-hover hover:text-ink']"
      :aria-expanded="done.olderOpen.value"
      data-testid="done-older-toggle"
      @click="done.olderOpen.value = !done.olderOpen.value"
    >
      <span>{{ group.label }}</span>
      <svg viewBox="0 0 16 16" class="size-3 shrink-0 transition-transform" :class="done.olderOpen.value && 'rotate-180'" stroke-width="1.6" v-bind="STROKE_ICON_ATTRS">
        <path d="M4 6l4 4 4-4" />
      </svg>
    </button>
    <div v-else :class="[GROUP_LABEL_CLASSES, 'px-1 pt-1']">{{ group.label }}</div>
    <template v-if="group.key !== 'older' || done.olderOpen.value">
      <BoardCard
        v-for="item in drag.cardsFor(DONE_COLUMN, group.items)"
        :key="item.id"
        :item="item"
        :column="DONE_COLUMN"
        density="compact"
        :dragging="drag.draggingId.value === item.id"
        @pointerdown="drag.start($event, item)"
        @open="emit('open', item.id)"
        @action="emit('action', item.id, $event)"
      />
    </template>
  </template>
  <DropGhost
    v-if="drag.isHovering(DONE_COLUMN) && drag.columnAccepts(DONE_COLUMN)"
    :item="drag.draggingItem.value"
    :card-height="drag.cardSize.value.height"
    :max-height="DONE_GHOST_MAX_HEIGHT"
  />
  <button
    v-if="grouping.totalCount > DONE_RECENT_LIMIT"
    type="button"
    data-testid="done-show-all"
    class="mt-1 self-start cursor-pointer rounded-sm px-1 py-0.5 text-caption font-medium text-accent transition-colors hover:underline"
    @click="done.showAll.value = !done.showAll.value"
  >
    {{ showAllLabel }}
  </button>
</template>
