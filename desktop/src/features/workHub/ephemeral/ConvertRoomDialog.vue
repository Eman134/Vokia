<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ArrowUpRight } from 'lucide-vue-next'
import UiButton from '../../../ui/UiButton.vue'
import UiModal from '../../../ui/UiModal.vue'
import UiNotice from '../../../ui/UiNotice.vue'
import { useProjects } from '../../projects/useProjects'
import { useWorkHub } from '../useWorkHub'
import { useEphemeral } from './useEphemeral'

const FIELD_CLASSES = 'w-full rounded-md border border-line bg-surface-2 px-2.5 py-2 text-caption text-ink outline-none focus:border-accent'

const { t } = useI18n()
const workHub = useWorkHub()
const ephemeral = useEphemeral()
const projects = useProjects()

const targetProjectId = ref<number | null>(null)
const name = ref('')
const busy = ref(false)
const errorMessage = ref<string | null>(null)
const isCard = computed(() => workHub.conversion?.mode !== 'channel')
const title = computed(() => t(isCard.value ? 'workHub.turnIntoCard' : 'workHub.turnIntoChannel'))

watch(
  () => workHub.conversion,
  (conversion) => {
    if (!conversion) return
    targetProjectId.value = conversion.room.projectId ?? projects.selected?.id ?? projects.projects[0]?.id ?? null
    name.value = conversion.room.title
    errorMessage.value = null
  },
)

function close(): void {
  workHub.conversion = null
}

async function submit(): Promise<void> {
  const conversion = workHub.conversion
  if (!conversion || !targetProjectId.value || busy.value) return
  busy.value = true
  errorMessage.value = null
  try {
    const result = await ephemeral.promote(
      conversion.room.id,
      targetProjectId.value,
      conversion.mode,
      name.value.trim() || conversion.room.title,
    )
    close()
    await workHub.onPromoted(result)
  } catch (error) {
    errorMessage.value = String(error)
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <UiModal :open="workHub.conversion !== null" :title="title" :busy="busy" @close="close">
    <form id="convert-room-form" class="flex flex-col gap-4" @submit.prevent="void submit()">
      <p class="text-caption text-muted">{{ t(isCard ? 'workHub.convertCardHint' : 'workHub.convertChannelHint') }}</p>

      <label class="flex flex-col gap-1.5">
        <span class="text-caption font-medium text-ink">{{ t('workHub.convertProject') }}</span>
        <select v-model="targetProjectId" :class="[FIELD_CLASSES, 'cursor-pointer']">
          <option v-for="project in projects.projects" :key="project.id" :value="project.id">{{ project.name }}</option>
        </select>
      </label>

      <label class="flex flex-col gap-1.5">
        <span class="text-caption font-medium text-ink">{{ t(isCard ? 'workHub.convertCardName' : 'workHub.convertChannelName') }}</span>
        <input v-model="name" type="text" :class="FIELD_CLASSES" />
      </label>

      <UiNotice v-if="errorMessage" :text="errorMessage" @close="errorMessage = null" />
    </form>

    <template #footer>
      <UiButton variant="quiet" size="sm" :disabled="busy" @press="close">{{ t('common.cancel') }}</UiButton>
      <UiButton variant="primary" size="sm" :disabled="!targetProjectId || busy" @press="void submit()">
        <ArrowUpRight class="size-3.5" />
        <span>{{ busy ? t('workHub.converting') : title }}</span>
      </UiButton>
    </template>
  </UiModal>
</template>
