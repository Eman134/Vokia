<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { Hash } from 'lucide-vue-next'
import { INK_FOCUS_CLASSES, SELECTED_CHOICE_CLASSES } from '../../../ui/handDrawn'
import UiButton from '../../../ui/UiButton.vue'
import UiModal from '../../../ui/UiModal.vue'
import UiNotice from '../../../ui/UiNotice.vue'
import { useProjects } from '../../projects/useProjects'
import { useWorkHub } from '../useWorkHub'
import { CLEANUP_OPTIONS, isCleanupSelected } from './roomCleanup'
import { useEphemeral } from './useEphemeral'

const CHOICE_CLASSES = `cursor-pointer rounded-md border px-3 py-1.5 text-caption transition-colors ${INK_FOCUS_CLASSES}`
const IDLE_CHOICE_CLASSES = 'border-line bg-surface-2 text-muted hover:bg-hover hover:text-ink'

const { t } = useI18n()
const workHub = useWorkHub()
const ephemeral = useEphemeral()
const projects = useProjects()
const room = computed(() => ephemeral.rooms.find((item) => item.id === workHub.settingsRoomId) ?? null)
const errorMessage = ref<string | null>(null)

watch(() => workHub.settingsRoomId, () => (errorMessage.value = null))

async function apply(change: Promise<unknown>): Promise<void> {
  errorMessage.value = null
  try {
    await change
  } catch (error) {
    errorMessage.value = String(error)
  }
}

function setProject(event: Event): void {
  const value = (event.target as HTMLSelectElement).value
  if (room.value) void apply(ephemeral.setProject(room.value.id, value === '' ? null : Number(value)))
}

function setCleanup(hours: number | null): void {
  if (room.value) void apply(ephemeral.setTemporary(room.value.id, hours !== null, hours))
}

function close(): void {
  workHub.settingsRoomId = null
}

function convertToChannel(): void {
  if (!room.value) return
  workHub.conversion = { room: room.value, mode: 'channel' }
  close()
}
</script>

<template>
  <UiModal :open="room !== null" :title="t('workHub.roomSettings')" @close="close">
    <div v-if="room" class="flex flex-col gap-4" data-testid="room-settings">
      <UiNotice v-if="errorMessage" :text="errorMessage" @close="errorMessage = null" />

      <label class="flex flex-col gap-1.5">
        <span class="text-caption font-medium text-ink">{{ t('workHub.settingsProject') }}</span>
        <select
          :value="room.projectId ?? ''"
          class="w-full cursor-pointer rounded-md border border-line bg-surface-2 px-2.5 py-2 text-caption text-ink outline-none focus:border-accent"
          @change="setProject"
        >
          <option value="">{{ t('workHub.noProject') }}</option>
          <option v-for="project in projects.projects" :key="project.id" :value="project.id">{{ project.name }}</option>
        </select>
      </label>

      <div class="flex flex-col gap-1.5">
        <span class="text-caption font-medium text-ink">{{ t('workHub.settingsExpiry') }}</span>
        <div class="flex flex-wrap gap-1.5">
          <button
            v-for="option in CLEANUP_OPTIONS"
            :key="String(option.hours)"
            type="button"
            :aria-pressed="isCleanupSelected(room, option.hours)"
            :class="[CHOICE_CLASSES, isCleanupSelected(room, option.hours) ? SELECTED_CHOICE_CLASSES : IDLE_CHOICE_CLASSES]"
            @click="setCleanup(option.hours)"
          >
            {{ t(option.labelKey) }}
          </button>
        </div>
      </div>
    </div>

    <template v-if="room" #footer>
      <div class="flex w-full items-center justify-between gap-2">
        <UiButton variant="quiet" size="sm" data-testid="room-settings-to-channel" @press="convertToChannel">
          <Hash class="size-3.5" />
          <span>{{ t('workHub.turnIntoChannel') }}</span>
        </UiButton>
        <UiButton variant="primary" size="sm" @press="close">{{ t('common.done') }}</UiButton>
      </div>
    </template>
  </UiModal>
</template>
