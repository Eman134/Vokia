<script setup lang="ts">
import { onMounted, onUnmounted } from 'vue'
import { useI18n } from 'vue-i18n'
import { useBalloons } from './useBalloons'
import UiButton from '../../ui/UiButton.vue'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import { INK_FOCUS_CLASSES, STICKY_INK_VARS } from '../../ui/handDrawn'
import VokiaMascot from '../brand/VokiaMascot.vue'

const store = useBalloons()
const { t } = useI18n()

const CONTAINER_CLASSES =
  'pointer-events-none flex w-80 max-w-full shrink-0 flex-col items-stretch gap-2'
const STACK_PILED_CLASSES = 'grid px-1 py-1'
const STICKY_PILED_CELL_CLASSES = '[grid-area:1/1] transition-transform duration-150 motion-reduce:transition-none'
const PILE_VISIBLE_DEPTH = 3
const PILE_PEEK_PX = 8
// A inclinação fica ≤ 1,5°; alterna o lado por camada para parecer post-its soltos.
const PILE_TILT_DEG = 1.5
const STICKY_CLASSES = `pointer-events-auto rounded-sm bg-mark-yellow p-3 text-ink shadow-paper ${STICKY_INK_VARS}`
const DISMISS_ALL_CLASSES =
  `pointer-events-auto self-end cursor-pointer rounded-sm border border-line bg-surface px-2.5 py-1 text-tiny font-medium text-muted shadow-paper hover:text-ink ${INK_FOCUS_CLASSES}`

function pileStyle(index: number): Record<string, string | number> {
  const depth = store.items.length - 1 - index
  const tilt = depth % 2 === 0 ? -PILE_TILT_DEG : PILE_TILT_DEG
  return {
    transform: `translateY(${-depth * PILE_PEEK_PX}px) rotate(${tilt}deg)`,
    zIndex: index,
    opacity: depth < PILE_VISIBLE_DEPTH ? 1 : 0,
    pointerEvents: depth === 0 ? 'auto' : 'none',
  }
}

function onKeydown(event: KeyboardEvent): void {
  if (event.key !== 'Escape' || event.defaultPrevented || store.panelOpen || store.items.length === 0) {
    return
  }
  const latest = store.items[store.items.length - 1]
  if (latest !== undefined) {
    store.dismiss(latest.id)
  }
}

onMounted(() => window.addEventListener('keydown', onKeydown))
onUnmounted(() => window.removeEventListener('keydown', onKeydown))
</script>

<template>
  <div v-if="store.items.length > 0 && !store.panelOpen" :class="CONTAINER_CLASSES">
    <button
      v-if="store.items.length >= 2"
      type="button"
      :class="DISMISS_ALL_CLASSES"
      @click="store.dismissAll()"
    >
      {{ t('balloon.dismissAll') }}
    </button>
    <div :class="STACK_PILED_CLASSES">
      <div
        v-for="(item, index) in store.items"
        :key="item.id"
        role="status"
        :class="[STICKY_CLASSES, STICKY_PILED_CELL_CLASSES]"
        :style="pileStyle(index)"
        @mouseenter="store.setHovered(item.id, true)"
        @mouseleave="store.setHovered(item.id, false)"
        @click="store.markPopupRead(item.id)"
      >
        <div class="flex items-start gap-2">
          <VokiaMascot v-if="item.mascot" :look="item.mascot" :size="28" />
          <p class="min-w-0 flex-1 text-label font-semibold text-ink">{{ item.title }}</p>
          <UiCloseButton compact class="-mt-1.5 -mr-1.5" :label="t('balloon.dismiss')" data-testid="balloon-close" @click.stop @press="store.dismiss(item.id)" />
        </div>
        <p v-if="item.text" class="text-caption text-muted">{{ item.text }}</p>
        <details v-if="item.details" class="mt-1 text-tiny text-muted" data-testid="balloon-details">
          <summary class="cursor-pointer select-none hover:text-ink">{{ t('team.message.viewTechnicalDetail') }}</summary>
          <p class="mt-1 max-h-40 overflow-auto whitespace-pre-wrap wrap-break-word font-mono">{{ item.details }}</p>
        </details>
        <p v-if="store.confirmations[item.id] !== undefined" class="mt-2 text-label font-semibold text-ok">
          {{ store.confirmations[item.id] }}
        </p>
        <div v-else-if="item.actions.length > 0" class="mt-2 flex flex-wrap justify-end gap-1.5">
          <UiButton
            v-for="action in item.actions"
            :key="action.id"
            :variant="action.primary ? 'primary' : 'quiet'"
            size="sm"
            class="max-w-full"
            :title="action.label"
            :disabled="action.disabled"
            @press="store.act(item.id, action.id)"
          >
            <span class="truncate">{{ action.label }}</span>
          </UiButton>
        </div>
      </div>
    </div>
  </div>
</template>
