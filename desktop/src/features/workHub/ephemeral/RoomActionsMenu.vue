<script setup lang="ts">
import { nextTick, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Bookmark, Check, Pencil, Pin, PinOff, RotateCcw, Settings, SquareKanban, Trash2 } from 'lucide-vue-next'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiButton from '../../../ui/UiButton.vue'
import UiModal from '../../../ui/UiModal.vue'
import { useWorkHub } from '../useWorkHub'
import type { EphemeralRoom } from './ephemeralApi'
import { useEphemeral } from './useEphemeral'
import { useDismiss } from '../../../ui/useDismiss'

const MENU_WIDTH = 232
const MENU_HEIGHT = 220
const VIEWPORT_PADDING = 8
const ITEM_CLASSES = `flex w-full cursor-pointer items-center gap-2 rounded-md px-2.5 py-1.5 text-left text-caption font-medium transition-colors duration-150 ${INK_FOCUS_CLASSES} motion-reduce:transition-none`
const DEFAULT_ITEM_CLASSES = 'text-ink hover:bg-hover [&_svg]:text-muted hover:[&_svg]:text-ink'
const DANGER_ITEM_CLASSES = 'text-danger hover:bg-danger/10'

const emit = defineEmits<{ toggle: [roomId: string | null] }>()

const { t } = useI18n()
const workHub = useWorkHub()
const ephemeral = useEphemeral()
const state = ref<{ room: EphemeralRoom; x: number; y: number } | null>(null)
const renamingRoom = ref<EphemeralRoom | null>(null)
const renameDraft = ref('')
const renameInput = ref<HTMLInputElement>()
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
const togglePin = (room: EphemeralRoom) => {
  const key = `room:${room.id}`
  void workHub.setThreadPinned(key, !workHub.isPinned(key))
}
const toggleConcluded = (room: EphemeralRoom) => void ephemeral.setConcluded(room.id, !room.isConcluded)
const openRename = (room: EphemeralRoom) => {
  renamingRoom.value = room
  renameDraft.value = room.title
  void nextTick(() => {
    renameInput.value?.focus()
    renameInput.value?.select()
  })
}
const openSettings = (room: EphemeralRoom) => (workHub.settingsRoomId = room.id)
const turnIntoCard = (room: EphemeralRoom) => (workHub.conversion = { room, mode: 'task' })
const discard = (room: EphemeralRoom) => void workHub.discardRoom(room)

async function submitRename(): Promise<void> {
  const room = renamingRoom.value
  const next = renameDraft.value.trim()
  if (!room || !next) return
  await ephemeral.rename(room.id, next)
  renamingRoom.value = null
}

useDismiss({
  active: () => state.value !== null,
  roots: () => [menu.value],
  onOutside: () => close(),
  onEscape: () => close(true),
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
      <button type="button" role="menuitem" data-testid="room-menu-pin" :class="[ITEM_CLASSES, DEFAULT_ITEM_CLASSES]" @click="run(togglePin)">
        <component :is="workHub.isPinned(`room:${state.room.id}`) ? PinOff : Pin" class="size-3.5 shrink-0" />
        <span>{{ workHub.isPinned(`room:${state.room.id}`) ? t('team.threads.unpin') : t('team.threads.pin') }}</span>
      </button>
      <button type="button" role="menuitem" data-testid="room-menu-conclude" :class="[ITEM_CLASSES, DEFAULT_ITEM_CLASSES]" @click="run(toggleConcluded)">
        <component :is="state.room.isConcluded ? RotateCcw : Check" class="size-3.5 shrink-0" />
        <span>{{ state.room.isConcluded ? t('team.threads.reopen') : t('team.threads.conclude') }}</span>
      </button>
      <button type="button" role="menuitem" data-testid="room-menu-rename" :class="[ITEM_CLASSES, DEFAULT_ITEM_CLASSES]" @click="run(openRename)">
        <Pencil class="size-3.5 shrink-0" />
        <span>{{ t('common.rename') }}</span>
      </button>
      <button
        v-if="state.room.isTemporary"
        type="button"
        role="menuitem"
        data-testid="room-menu-make-permanent"
        :class="[ITEM_CLASSES, DEFAULT_ITEM_CLASSES]"
        @click="run(makePermanent)"
      >
        <Bookmark class="size-3.5 shrink-0" />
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

  <UiModal :open="renamingRoom !== null" :title="t('common.rename')" @close="renamingRoom = null">
    <form class="flex flex-col gap-3" @submit.prevent="void submitRename()">
      <input
        ref="renameInput"
        v-model="renameDraft"
        type="text"
        maxlength="80"
        class="h-9 w-full rounded-md border border-line bg-surface-2 px-3 text-body text-ink outline-none focus:border-accent"
      />
      <div class="flex justify-end gap-2">
        <UiButton variant="quiet" size="sm" @press="renamingRoom = null">{{ t('common.cancel') }}</UiButton>
        <UiButton variant="primary" size="sm" :disabled="!renameDraft.trim()" @press="void submitRename()">{{ t('common.save') }}</UiButton>
      </div>
    </form>
  </UiModal>
</template>
