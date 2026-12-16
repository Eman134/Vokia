<script setup lang="ts">
import type { BacklogItem } from '../backlogTypes'

// A vaga não passa da altura máxima da coluna (compacta na Done) para não empurrar a lista inteira.
const props = defineProps<{ item: BacklogItem | null; cardHeight: number; maxHeight: number }>()
</script>

<template>
  <div
    class="rounded-sm border-2 border-dashed border-accent/60 bg-accent-soft/35 px-2.5 py-2 text-caption text-accent/80 select-none"
    :style="{ minHeight: `${Math.min(props.cardHeight, props.maxHeight)}px` }"
    aria-hidden="true"
    data-testid="drop-ghost"
  >
    <span class="font-mono text-tiny font-bold">{{ item?.publicId ?? item?.id }}</span>
    <p class="truncate font-semibold">{{ item?.title }}</p>
  </div>
</template>
