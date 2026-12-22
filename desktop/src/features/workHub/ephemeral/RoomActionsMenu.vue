<script setup lang="ts">
import { nextTick, onMounted, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Pin, Settings, SquareKanban, Trash2 } from 'lucide-vue-next'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import { useWorkHub } from '../useWorkHub'
import type { EphemeralRoom } from './ephemeralApi'
import { useEphemeral } from './useEphemeral'

const MENU_WIDTH = 232
const MENU_HEIGHT = 152
const VIEWPORT_PADDING = 8
const ITEM_CLASSES = `flex w-full cursor-pointer items-center gap-2 rounded-md px-2.5 py-1.5 text-left text-caption font-medium transition-colors duration-150 ${INK_FOCUS_CLASSES} motion-reduce:transition-none`
const DEFAULT_ITEM_CLASSES = 'text-ink hover:bg-hover [&_svg]:text-muted hover:[&_svg]:text-ink'
const DANGER_ITEM_CLASSES = 'text-danger hover:bg-danger/10'

const emit = defineEmits<{ toggle: [roomId: string | null] }>()

const { t } = useI18n()
const workHub = useWorkHub()
const ephemeral = useEphemeral()
const state = ref<{ room: EphemeralRoom; x: number; y: number } | null>(null)
const menu = ref<HTMLElement>()
let opener: HTMLElement | null = null

async function open(room: EphemeralRoom, x: number, y: number, from: HTMLElement | null): Promise<void> {
  opener = from
  state.value = {
    room,
    x: Math.max(VIEWPORT_PADDING, Math.min(x, window.innerWidth - MENU_WIDTH - VIEWPORT_PADDING)),
    y: Math.max(VIEWPORT_PADDING, Math.min(y, window.innerHeight - MENU_HEIGHT - VIEWPORT_PADDING)),
  }
  emit('toggle', room.id)
  await nextTick()
  menu.value?.querySelector<HTMLElement>('[role="menuitem"]')?.focus()
}

function close(restoreFocus = false): void {
  if (!state.value) return
  state.value = null
  if (restoreFocus) opener?.focus()
  opener = null
  emit('toggle', null)
}

function run(action: (room: EphemeralRoom) => void): void {
  const room = state.value?.room
  if (!room) return
  close()
  action(room)
}

const makePermanent = (room: EphemeralRoom) => void ephemeral.setTemporary(room.id, false, null)
const openSettings = (room: EphemeralRoom) => (workHub.settingsRoomId = room.id)
const turnIntoCard = (room: EphemeralRoom) => (workHub.conversion = { room, mode: 'task' })
const discard = (room: EphemeralRoom) => void workHub.discardRoom(room)

function onPointerDown(event: PointerEvent): void {
  if (!(event.target instanceof Node && menu.value?.contains(event.target))) close()
}

function onKeydown(event: KeyboardEvent): void {
  if (event.key === 'Escape') close(true)
}

onMounted(() => {
  window.addEventListener('pointerdown', onPointerDown)
  window.addEventListener('keydown', onKeydown)
})
onUnmounted(() => {
  window.removeEventListener('pointerdown', onPointerDown)
  window.removeEventListener('keydown', onKeydown)
})

defineExpose({ open })
</script>

<template>
  <Teleport to="body">
    <div
      v-if="state"
      ref="menu"
      role="menu"
      :style="{ left: `${state.x}px`, top: `${state.y}px`, width: `${MENU_WIDTH}px` }"
      class="fixed z-50 flex flex-col gap-0.5 rounded-md border border-line bg-surface p-1 shadow-paper"
    >
      <button
        v-if="state.room.isTemporary"
        type="button"
        role="menuitem"
        data-testid="room-menu-make-permanent"
        :class="[ITEM_CLASSES, DEFAULT_ITEM_CLASSES]"
        @click="run(makePermanent)"
      >
        <Pin class="size-3.5 shrink-0" />
        <span>{{ t('workHub.makePermanent') }}</span>
      </button>
      <button type="button" role="menuitem" data-testid="room-menu-settings" :class="[ITEM_CLASSES, DEFAULT_ITEM_CLASSES]" @click="run(openSettings)">
        <Settings class="size-3.5 shrink-0" />
        <span>{{ t('workHub.roomSettings') }}</span>
      </button>
      <button type="button" role="menuitem" data-testid="room-menu-card" :class="[ITEM_CLASSES, DEFAULT_ITEM_CLASSES]" @click="run(turnIntoCard)">
        <SquareKanban class="size-3.5 shrink-0" />
        <span>{{ t('workHub.turnIntoCard') }}</span>
      </button>
      <hr class="mx-1 my-0.5 border-t border-line" />
      <button type="button" role="menuitem" :class="[ITEM_CLASSES, DANGER_ITEM_CLASSES]" @click="run(discard)">
        <Trash2 class="size-3.5 shrink-0" />
        <span>{{ t('workHub.discard') }}</span>
      </button>
    </div>
  </Teleport>
</template>
