<script setup lang="ts">
import { computed, ref, useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import { useDismiss } from '../../ui/useDismiss'
import AgentPortrait from '../team/AgentPortrait.vue'
import { useRoster } from '../team/useRoster'
import type { PlacedAssembly, PlacedCursor, PlacedPin, StageRect } from './usePrototypeOverlays'

const props = defineProps<{ cursors: PlacedCursor[]; pins: PlacedPin[]; assemblies: PlacedAssembly[]; area: StageRect | null }>()
const emit = defineEmits<{ resolve: [commentId: string]; remove: [commentId: string] }>()

const PIN_SIZE_PX = 22
const PIN_ACTION_CLASSES = `cursor-pointer rounded-sm px-1.5 py-0.5 text-tiny font-medium text-muted hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`

const { t } = useI18n()
const roster = useRoster()
const openPin = ref<string | null>(null)

const nameOf = (author: string) => (author === 'user' ? t('prototype.you') : roster.nameOf(author))
const pinOf = computed(() => props.pins.find((pin) => pin.comment.id === openPin.value) ?? null)
const pinCard = useTemplateRef<HTMLElement>('pinCard')

function closePin(): void {
  openPin.value = null
}

useDismiss({
  active: () => pinOf.value !== null,
  roots: () => [pinCard.value],
  // O próprio pino já alterna o cartão no clique.
  ignore: '[data-testid="prototype-comment-pin"]',
  onOutside: closePin,
  onEscape: closePin,
})
</script>

<template>
  <div
    v-if="area"
    class="pointer-events-none absolute z-20 rounded-sm border-2 border-dashed border-accent bg-accent/10"
    :style="{ left: `${area.x}px`, top: `${area.y}px`, width: `${area.width}px`, height: `${area.height}px` }"
    data-testid="prototype-area"
  />

  <div
    v-for="placed in cursors"
    :key="placed.cursor.author"
    class="pointer-events-none absolute z-20 rounded-sm outline-2 outline-offset-2 outline-accent transition-all duration-300 motion-safe:animate-pulse"
    :style="{ left: `${placed.rect.x}px`, top: `${placed.rect.y}px`, width: `${placed.rect.width}px`, height: `${placed.rect.height}px` }"
    data-testid="prototype-agent-cursor"
  >
    <span class="absolute top-full left-0 mt-2 inline-flex items-center gap-1.5 rounded-full bg-accent py-0.5 pr-2.5 pl-0.5 text-tiny font-semibold whitespace-nowrap text-accent-ink shadow-paper">
      <AgentPortrait :who="placed.cursor.author" :size="18" />
      {{ t('prototype.agentEditing', { agent: nameOf(placed.cursor.author) }) }}
    </span>
  </div>

  <div
    v-for="assembly in assemblies"
    :key="assembly.frameId"
    class="pointer-events-none absolute z-20 rounded-sm outline-2 outline-offset-2 outline-accent/70 transition-all duration-300 ease-out motion-reduce:transition-none"
    :style="{ left: `${assembly.rect.x}px`, top: `${assembly.rect.y}px`, width: `${assembly.rect.width}px`, height: `${assembly.rect.height}px` }"
    data-testid="prototype-assembly-cursor"
  >
    <span class="absolute right-0 bottom-0 flex translate-x-1/2 translate-y-1/2 flex-col items-start gap-1">
      <svg class="size-5 -translate-x-1 -translate-y-1 text-accent" viewBox="0 0 20 20" fill="currentColor" aria-hidden="true">
        <path d="M3 2l13 7-5.5 1.7L8 16z" stroke="white" stroke-width="1.2" stroke-linejoin="round" />
      </svg>
      <span v-if="assembly.author" class="inline-flex items-center gap-1.5 rounded-full bg-accent py-0.5 pr-2.5 pl-0.5 text-tiny font-semibold whitespace-nowrap text-accent-ink shadow-paper">
        <AgentPortrait :who="assembly.author" :size="18" />
        {{ t('prototype.agentAssembling', { agent: nameOf(assembly.author) }) }}
      </span>
    </span>
  </div>

  <button
    v-for="(placed, index) in pins"
    :key="placed.comment.id"
    type="button"
    data-no-pan
    class="absolute z-20 grid cursor-pointer place-items-center rounded-full rounded-bl-none bg-accent font-mono text-tiny font-semibold text-accent-ink shadow-paper"
    :class="INK_FOCUS_CLASSES"
    :style="{ left: `${placed.rect.x + placed.rect.width - PIN_SIZE_PX / 2}px`, top: `${placed.rect.y - PIN_SIZE_PX / 2}px`, width: `${PIN_SIZE_PX}px`, height: `${PIN_SIZE_PX}px` }"
    :aria-label="t('prototype.commentPin', { text: placed.comment.text })"
    data-testid="prototype-comment-pin"
    @click.stop="openPin = openPin === placed.comment.id ? null : placed.comment.id"
    @pointerdown.stop
  >
    {{ index + 1 }}
  </button>

  <div
    v-if="pinOf"
    ref="pinCard"
    data-no-pan
    class="absolute z-30 flex w-64 flex-col gap-1.5 rounded-md border border-line bg-surface p-2.5 shadow-paper"
    :style="{ left: `${pinOf.rect.x + pinOf.rect.width + 16}px`, top: `${pinOf.rect.y}px` }"
    @click.stop
    @pointerdown.stop
  >
    <div class="flex items-center justify-between gap-2">
      <span class="truncate text-tiny text-muted">{{ nameOf(pinOf.comment.author) }}</span>
      <UiCloseButton compact class="-mt-1 -mr-1" data-testid="prototype-comment-close" @press="closePin" />
    </div>
    <p class="text-caption whitespace-pre-wrap text-ink">{{ pinOf.comment.text }}</p>
    <div class="flex justify-end gap-1">
      <button type="button" :class="PIN_ACTION_CLASSES" @click="emit('remove', pinOf.comment.id); openPin = null">{{ t('common.delete') }}</button>
      <button type="button" :class="PIN_ACTION_CLASSES" @click="emit('resolve', pinOf.comment.id); openPin = null">{{ t('prototype.resolveComment') }}</button>
    </div>
  </div>
</template>
