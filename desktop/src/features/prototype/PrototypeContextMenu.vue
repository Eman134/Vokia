<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'

export interface PrototypeMenuItem {
  id: string
  label: string
}

const MENU_WIDTH_PX = 176
const MENU_ITEM_HEIGHT_PX = 32
const VIEWPORT_MARGIN_PX = 8
const ITEM_CLASSES = 'flex w-full cursor-pointer items-center rounded-sm px-2 py-1.5 text-left text-caption text-ink transition-colors hover:bg-hover focus-visible:bg-hover focus-visible:outline-none'

const props = defineProps<{ x: number; y: number; items: PrototypeMenuItem[] }>()
const emit = defineEmits<{ pick: [id: string]; close: [] }>()

const root = ref<HTMLElement>()
const left = computed(() => Math.max(VIEWPORT_MARGIN_PX, Math.min(props.x, window.innerWidth - MENU_WIDTH_PX - VIEWPORT_MARGIN_PX)))
const top = computed(() => Math.max(VIEWPORT_MARGIN_PX, Math.min(props.y, window.innerHeight - props.items.length * MENU_ITEM_HEIGHT_PX - VIEWPORT_MARGIN_PX)))

function onPointerDown(event: PointerEvent): void {
  if (root.value && !root.value.contains(event.target as Node | null)) emit('close')
}

function onKeydown(event: KeyboardEvent): void {
  if (event.key !== 'Escape') return
  event.stopPropagation()
  emit('close')
}

function onWindowBlur(): void {
  emit('close')
}

onMounted(() => {
  document.addEventListener('pointerdown', onPointerDown, true)
  document.addEventListener('keydown', onKeydown, true)
  window.addEventListener('blur', onWindowBlur)
  root.value?.querySelector('button')?.focus()
})
onBeforeUnmount(() => {
  document.removeEventListener('pointerdown', onPointerDown, true)
  document.removeEventListener('keydown', onKeydown, true)
  window.removeEventListener('blur', onWindowBlur)
})
</script>

<template>
  <div
    ref="root"
    role="menu"
    data-testid="prototype-context-menu"
    :style="{ left: `${left}px`, top: `${top}px`, width: `${MENU_WIDTH_PX}px` }"
    class="fixed z-40 flex flex-col rounded-md border border-line bg-surface p-1 shadow-paper"
    @contextmenu.prevent
  >
    <button v-for="item in items" :key="item.id" type="button" role="menuitem" :class="ITEM_CLASSES" :data-testid="`prototype-menu-${item.id}`" @click="emit('pick', item.id)">
      {{ item.label }}
    </button>
  </div>
</template>
