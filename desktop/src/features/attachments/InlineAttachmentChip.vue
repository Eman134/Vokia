<script setup lang="ts">
import { attachmentIconPath } from './attachmentBlock'
import UiIcon from '../../ui/UiIcon.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'

defineProps<{
  attachmentId: string
  name: string
  markerText: string
  previewSrc?: string | null
}>()

const emit = defineEmits<{
  expand: [id: string]
  remove: [id: string, name: string]
}>()
</script>

<template>
  <span :data-attachment-inline="attachmentId" class="relative inline-block align-baseline">
    <!-- Mantém exatamente a largura do marcador `[nome]` no espelho para não desalinhar o cursor. -->
    <span class="invisible select-none">{{ markerText }}</span>
    <span
      class="pointer-events-auto absolute inset-y-0.5 inset-x-0 z-10 inline-flex items-center gap-1 rounded-full bg-surface px-1.5 text-caption text-ink shadow-seg"
    >
      <button
        v-if="previewSrc"
        type="button"
        class="flex min-w-0 flex-1 cursor-zoom-in items-center gap-1 rounded-full hover:text-accent"
        :class="INK_FOCUS_CLASSES"
        :aria-label="`Ampliar ${name}`"
        :title="name"
        @mousedown.prevent
        @click.stop="emit('expand', attachmentId)"
      >
        <img :src="previewSrc" :alt="name" class="size-3.5 shrink-0 rounded-sm object-cover" />
        <span class="min-w-0 truncate">{{ name }}</span>
      </button>
      <span v-else class="flex min-w-0 flex-1 items-center gap-1" :title="name">
        <UiIcon :path="attachmentIconPath(name)" class="size-3 shrink-0 text-muted" />
        <span class="min-w-0 truncate">{{ name }}</span>
      </span>
      <button
        type="button"
        :aria-label="`Remover ${name}`"
        class="flex size-3.5 shrink-0 cursor-pointer items-center justify-center rounded-full text-muted hover:bg-hover hover:text-ink"
        :class="INK_FOCUS_CLASSES"
        @mousedown.prevent
        @click.stop="emit('remove', attachmentId, name)"
      >
        ×
      </button>
    </span>
  </span>
</template>
