<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import UiDeleteButton from '../../../ui/UiDeleteButton.vue'
import UiProgress from '../../../ui/UiProgress.vue'
import { currentLocale } from '../../../i18n'
import type { WhisperDownloadProgress, WhisperModelId, WhisperStatus } from '../../transcription/transcriptionApi'

const MB_PER_GB = 1000
const ROW_CLASSES = 'flex flex-wrap items-center justify-between gap-3 rounded-md border px-3 py-2.5'

const props = defineProps<{
  status: WhisperStatus
  downloading: WhisperModelId | null
  progress: WhisperDownloadProgress | null
  percent: number
}>()
const emit = defineEmits<{ choose: [WhisperModelId]; download: [WhisperModelId]; remove: [WhisperModelId] }>()

const { t } = useI18n()
const expanded = ref(false)

const usable = (model: WhisperStatus['models'][number]) => model.downloaded && props.status.binaryInstalled
const hiddenCount = computed(
  () => props.status.models.filter((model) => !usable(model) && model.id !== props.downloading).length,
)
const collapsible = computed(() => hiddenCount.value > 0 && hiddenCount.value < props.status.models.length)
const visibleModels = computed(() =>
  expanded.value || !collapsible.value
    ? props.status.models
    : props.status.models.filter((model) => usable(model) || model.id === props.downloading),
)

function sizeLabel(sizeMb: number): string {
  const inGb = sizeMb >= MB_PER_GB
  return new Intl.NumberFormat(currentLocale(), {
    style: 'unit',
    unit: inGb ? 'gigabyte' : 'megabyte',
    maximumFractionDigits: 1,
  }).format(inGb ? sizeMb / MB_PER_GB : sizeMb)
}
</script>

<template>
  <div class="flex flex-col gap-2 pb-3" data-testid="whisper-models">
    <div
      v-for="model in visibleModels"
      :key="model.id"
      :class="[ROW_CLASSES, usable(model) && status.activeModel === model.id ? 'border-ink/40 bg-surface-2' : 'border-line bg-paper']"
    >
      <component
        :is="usable(model) ? 'label' : 'div'"
        class="flex min-w-0 flex-1 items-center gap-2.5"
        :class="usable(model) && 'cursor-pointer'"
      >
        <input
          v-if="usable(model)"
          type="radio"
          name="whisper-model"
          class="size-3.5 shrink-0 cursor-pointer accent-ink"
          :checked="status.activeModel === model.id"
          @change="emit('choose', model.id)"
        />
        <span class="flex min-w-0 flex-col">
          <span class="text-control text-ink">
            {{ model.label }}
            <span class="ml-1 text-small text-muted">{{ sizeLabel(model.sizeMb) }}</span>
          </span>
          <span class="text-small text-muted">{{ t(`settings.transcription.modelHints.${model.id}`) }}</span>
        </span>
      </component>

      <UiDeleteButton
        v-if="usable(model)"
        :label="t('settings.transcription.deleteModel', { model: model.label })"
        :confirm-message="t('settings.transcription.deleteConfirm', { size: sizeLabel(model.sizeMb) })"
        :disabled="downloading !== null"
        @press="emit('remove', model.id)"
      />
      <UiButton v-else variant="quiet" size="sm" :disabled="downloading !== null" @press="emit('download', model.id)">
        {{ downloading === model.id ? t('settings.transcription.downloading') : t('settings.transcription.download') }}
      </UiButton>

      <div v-if="downloading === model.id" class="basis-full">
        <UiProgress :value="percent" />
        <p class="mt-1 text-small text-muted">
          {{
            progress?.stage === 'binary'
              ? t('transcription.setup.downloadingBinary')
              : t('transcription.setup.downloadingModel', { percent })
          }}
        </p>
      </div>
    </div>

    <UiButton
      v-if="collapsible"
      variant="quiet"
      size="sm"
      class="self-start"
      :aria-expanded="expanded"
      data-testid="whisper-models-toggle"
      @press="expanded = !expanded"
    >
      {{ expanded ? t('settings.transcription.fewerModels') : t('settings.transcription.moreModels', { count: hiddenCount }) }}
    </UiButton>
  </div>
</template>
