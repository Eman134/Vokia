<script setup lang="ts">
import BoardCard from './BoardCard.vue'
import { columnOf, isCompactColumn } from './boardColumns'
import type { CardDrag } from './useCardDrag'

defineProps<{ drag: CardDrag }>()
</script>

<template>
  <Teleport to="body">
    <div
      v-if="drag.draggingItem.value"
      class="pointer-events-none fixed z-50"
      :style="{
        left: `${drag.pointer.value.x - drag.cardSize.value.offsetX}px`,
        top: `${drag.pointer.value.y - drag.cardSize.value.offsetY}px`,
        width: `${drag.cardSize.value.width}px`,
      }"
      aria-hidden="true"
    >
      <BoardCard
        :item="drag.draggingItem.value"
        :column="columnOf(drag.draggingItem.value)"
        :density="isCompactColumn(columnOf(drag.draggingItem.value)) ? 'compact' : 'full'"
        floating
      />
    </div>
  </Teleport>
</template>
