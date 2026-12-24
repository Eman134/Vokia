<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiHandDivider from '../../../ui/UiHandDivider.vue'
import UiHandLine from '../../../ui/UiHandLine.vue'
import UiSkeleton from '../../../ui/UiSkeleton.vue'
import { colorVar } from '../backlogLabels'
import { COLUMN_LABEL, DEFAULT_COLUMN, type BacklogItem, type TaskCardAction } from '../backlogTypes'
import type { ColumnMeta } from '../tasksPageCopy'
import BoardCard from './BoardCard.vue'
import { DONE_COLUMN } from './boardColumns'
import ColumnSortMenu from './ColumnSortMenu.vue'
import type { ColumnSortKey } from './columnSort'
import DoneColumnCards from './DoneColumnCards.vue'
import DropGhost from './DropGhost.vue'
import {
  COLUMN_CLASSES,
  COLUMN_COUNT_CLASSES,
  COLUMN_DIVIDER_CLASSES,
  COLUMN_HEADER_CLASSES,
  COLUMN_TITLE_CLASSES,
  COLUMN_UNDERLINE_CLASSES,
  EMPTY_COLUMN_CLASSES,
  ICON_BUTTON_CLASSES,
  STROKE_ICON_ATTRS,
} from './tasksPageClasses'
import type { CardDrag } from './useCardDrag'
import type { DoneColumnState } from './useDoneColumn'
import type { TriageSelection } from './useTriageSelection'

const CARD_GHOST_MAX_HEIGHT = 84
const SKELETON_CARDS = 2
const INITIAL_VISIBLE_CARDS = 6

const props = defineProps<{
  column: ColumnMeta
  cards: BacklogItem[]
  dividerSeed: number | null
  dropClasses: string | false
  loading: boolean
  showEmptyHint: boolean
  drag: CardDrag
  selection: TriageSelection
  done: DoneColumnState
}>()
const sort = defineModel<ColumnSortKey>('sort', { required: true })
const emit = defineEmits<{ open: [itemId: string]; action: [itemId: string, action: TaskCardAction] }>()

const { t } = useI18n()
const expanded = ref(false)
const label = computed(() => COLUMN_LABEL[props.column.name])
const isBacklog = computed(() => props.column.name === DEFAULT_COLUMN)
const rendered = computed(() => props.drag.cardsFor(props.column.name, props.cards))
const visibleCards = computed(() =>
  expanded.value || rendered.value.length <= INITIAL_VISIBLE_CARDS
    ? rendered.value
    : rendered.value.slice(0, INITIAL_VISIBLE_CARDS),
)
const hiddenCount = computed(() => Math.max(0, rendered.value.length - visibleCards.value.length))
const canCollapse = computed(() => expanded.value && rendered.value.length > INITIAL_VISIBLE_CARDS)
const collapseLabel = computed(() => t('backlog.page.collapseColumn', { column: label.value }))
</script>

<template>
  <section
    role="listitem"
    :aria-label="label"
    :data-drop-column="column.name"
    :data-testid="`column-${column.name}`"
    :class="[COLUMN_CLASSES, dropClasses]"
  >
    <UiHandDivider v-if="dividerSeed !== null" :seed="dividerSeed" :class="COLUMN_DIVIDER_CLASSES" />
    <div :class="COLUMN_HEADER_CLASSES">
      <div :class="COLUMN_TITLE_CLASSES">
        <b class="truncate">{{ label }}</b>
        <span :class="COLUMN_COUNT_CLASSES">{{ cards.length }}</span>
        <UiHandLine :class="COLUMN_UNDERLINE_CLASSES" :style="{ color: colorVar(column.colorToken) }" />
      </div>
      <div class="flex shrink-0 items-center gap-0.5">
        <ColumnSortMenu v-model="sort" :column-label="label" :column-name="column.name" />
        <button
          v-if="column.name === DONE_COLUMN"
          type="button"
          :class="ICON_BUTTON_CLASSES"
          :aria-label="collapseLabel"
          :title="collapseLabel"
          data-testid="done-collapse-btn"
          @click="done.toggleCollapsed"
        >
          <svg viewBox="0 0 16 16" class="size-3.5" stroke-width="1.6" v-bind="STROKE_ICON_ATTRS">
            <path d="M6 3.5 10.5 8 6 12.5" />
          </svg>
        </button>
      </div>
    </div>
    <span v-if="showEmptyHint && cards.length === 0" :class="EMPTY_COLUMN_CLASSES">{{ t('backlog.emptyColumn') }}</span>
    <DoneColumnCards
      v-if="column.name === DONE_COLUMN"
      :cards="cards"
      :sort-key="sort"
      :drag="drag"
      :done="done"
      @open="emit('open', $event)"
      @action="(itemId, action) => emit('action', itemId, action)"
    />
    <template v-else>
      <template v-for="(item, slot) in visibleCards" :key="item.id">
        <DropGhost
          v-if="drag.showsGhostAt(column.name, slot)"
          :item="drag.draggingItem.value"
          :card-height="drag.cardSize.value.height"
          :max-height="CARD_GHOST_MAX_HEIGHT"
        />
        <BoardCard
          :item="item"
          :column="column.name"
          :density="isBacklog ? 'compact' : 'full'"
          :selectable="isBacklog && selection.canSelect(item)"
          :selected="isBacklog && selection.isSelected(item.id)"
          :dragging="drag.draggingId.value === item.id"
          @pointerdown="drag.start($event, item)"
          @open="emit('open', item.id)"
          @action="emit('action', item.id, $event)"
          @toggle-select="selection.toggle(item.id, $event)"
        />
      </template>
      <DropGhost
        v-if="drag.showsGhostAt(column.name, visibleCards.length) || (!expanded && drag.showsGhostAt(column.name, rendered.length))"
        :item="drag.draggingItem.value"
        :card-height="drag.cardSize.value.height"
        :max-height="CARD_GHOST_MAX_HEIGHT"
      />
      <button
        v-if="hiddenCount > 0 || canCollapse"
        type="button"
        data-testid="column-toggle-more"
        class="mt-0.5 inline-flex w-full cursor-pointer items-center justify-center rounded-md border border-dashed border-line bg-surface/60 px-2.5 py-1.5 text-tiny font-medium text-muted transition-colors hover:border-graphite hover:bg-hover hover:text-ink"
        @click="expanded = !expanded"
      >
        {{ hiddenCount > 0 ? t('sidebar.seeMore', { count: hiddenCount }) : t('sidebar.showLess') }}
      </button>
    </template>
    <UiSkeleton v-if="loading" type="card" :count="SKELETON_CARDS" />
  </section>
</template>
