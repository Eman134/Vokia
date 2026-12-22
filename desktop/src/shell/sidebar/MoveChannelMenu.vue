<script setup lang="ts">
import { nextTick, onMounted, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { moveFocusInContainer } from '../../ui/keyboardNav'
import { POPOVER_HEADING_CLASSES, POPOVER_ROW_CLASSES } from './sidebarClasses'

const MENU_WIDTH = 192
const MENU_HEIGHT = 180
const VIEWPORT_PADDING = 8

const props = defineProps<{ x: number; y: number; categories: readonly { id: string; name: string }[] }>()
const emit = defineEmits<{ move: [categoryId: string]; close: [] }>()

const { t } = useI18n()
const menu = ref<HTMLElement>()
const left = Math.max(VIEWPORT_PADDING, Math.min(props.x, window.innerWidth - MENU_WIDTH - VIEWPORT_PADDING))
const top = Math.max(VIEWPORT_PADDING, Math.min(props.y, window.innerHeight - MENU_HEIGHT - VIEWPORT_PADDING))

function onPointerDown(event: PointerEvent): void {
  if (!(event.target instanceof Node && menu.value?.contains(event.target))) emit('close')
}

function onKeydown(event: KeyboardEvent): void {
  if (event.key === 'Escape') {
    event.stopPropagation()
    emit('close')
  } else if (moveFocusInContainer(menu.value, '[role="menuitem"]', event.key)) {
    event.preventDefault()
  }
}

onMounted(async () => {
  document.addEventListener('pointerdown', onPointerDown)
  await nextTick()
  menu.value?.querySelector<HTMLElement>('[role="menuitem"]')?.focus()
})
onUnmounted(() => document.removeEventListener('pointerdown', onPointerDown))
</script>

<template>
  <Teleport to="body">
    <div
      ref="menu"
      role="menu"
      :aria-label="t('sidebar.category.move')"
      :style="{ left: `${left}px`, top: `${top}px`, width: `${MENU_WIDTH}px` }"
      class="fixed z-70 flex max-h-60 flex-col overflow-y-auto rounded-md border border-line bg-surface p-1 shadow-paper"
      @keydown="onKeydown"
    >
      <p :class="POPOVER_HEADING_CLASSES">{{ t('sidebar.category.move') }}</p>
      <button v-for="category in categories" :key="category.id" type="button" role="menuitem" :class="POPOVER_ROW_CLASSES" @click="emit('move', category.id)">
        <span class="min-w-0 flex-1 truncate">{{ category.name }}</span>
      </button>
    </div>
  </Teleport>
</template>
