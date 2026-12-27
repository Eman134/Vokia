<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import UiInput from '../../../ui/UiInput.vue'
import UiSelect from '../../../ui/UiSelect.vue'
import {
  STT_API_PRESETS,
  TRANSCRIPTION_ENGINES,
  type SttApiPreset,
  type TranscriptionEngine,
  type WhisperConfig,
  type WhisperStatus,
} from '../../transcription/transcriptionApi'
import SettingLabel from '../row/SettingLabel.vue'
import { ROW_CLASSES } from '../row/settingRowClasses'

const props = defineProps<{ status: WhisperStatus }>()
const emit = defineEmits<{ save: [patch: Partial<WhisperConfig>] }>()

const { t } = useI18n()

const hexPath = ref(props.status.hexPath)
const customCliCommand = ref(props.status.customCliCommand)
const apiUrl = ref(props.status.apiUrl)
const apiModel = ref(props.status.apiModel)
const apiKey = ref(props.status.apiKey)
const deepgramApiKey = ref(props.status.deepgramApiKey)
const deepgramModel = ref(props.status.deepgramModel)

watch(
  () => props.status,
  (next) => {
    hexPath.value = next.hexPath
    customCliCommand.value = next.customCliCommand
    apiUrl.value = next.apiUrl
    apiModel.value = next.apiModel
    apiKey.value = next.apiKey
    deepgramApiKey.value = next.deepgramApiKey
    deepgramModel.value = next.deepgramModel
  },
)

const engineOptions = computed(() =>
  TRANSCRIPTION_ENGINES.map((engine) => ({
    label: t(`settings.transcription.engines.${engine}`),
    value: engine,
  })),
)

const hexDirty = computed(() => hexPath.value.trim() !== props.status.hexPath)
const customCliDirty = computed(() => customCliCommand.value.trim() !== props.status.customCliCommand)
const apiDirty = computed(
  () =>
    apiUrl.value.trim() !== props.status.apiUrl ||
    apiModel.value.trim() !== props.status.apiModel ||
    apiKey.value.trim() !== props.status.apiKey,
)
const deepgramDirty = computed(
  () =>
    deepgramApiKey.value.trim() !== props.status.deepgramApiKey ||
    deepgramModel.value.trim() !== props.status.deepgramModel,
)

function chooseEngine(engine: string | undefined): void {
  if (!engine || engine === props.status.engine) return
  emit('save', { engine: engine as TranscriptionEngine })
}

function applyPreset(preset: SttApiPreset): void {
  apiUrl.value = preset.apiUrl
  apiModel.value = preset.apiModel
  emit('save', { apiUrl: preset.apiUrl, apiModel: preset.apiModel })
}

function saveHex(): void {
  emit('save', { hexPath: hexPath.value.trim() })
}

function saveCustomCli(): void {
  emit('save', { customCliCommand: customCliCommand.value.trim() })
}

function saveApi(): void {
  emit('save', {
    apiUrl: apiUrl.value.trim(),
    apiModel: apiModel.value.trim(),
    apiKey: apiKey.value.trim(),
  })
}

function saveDeepgram(): void {
  emit('save', {
    deepgramApiKey: deepgramApiKey.value.trim(),
    deepgramModel: deepgramModel.value.trim() || 'nova-3',
  })
}
</script>

<template>
  <div class="flex flex-col gap-2 pb-2" data-testid="settings-transcription-engine">
    <div :class="ROW_CLASSES">
      <SettingLabel
        :label="t('settings.transcription.engineLabel')"
        :hint="t(`settings.transcription.engineHints.${status.engine}`)"
      />
      <UiSelect
        :model-value="status.engine"
        :options="engineOptions"
        :label="t('settings.transcription.engineLabel')"
        data-testid="settings-transcription-engine-select"
        @update:model-value="chooseEngine"
      />
    </div>

    <div v-if="status.engine === 'hex'" class="flex flex-col gap-2 rounded-md border border-line bg-surface-2/40 p-3">
      <div class="flex flex-wrap items-center justify-between gap-2 text-caption">
        <span :class="status.hexInstalled ? 'font-medium text-ok' : 'font-medium text-warn'">
          {{ t(status.hexInstalled ? 'settings.transcription.hexDetected' : 'settings.transcription.hexMissing') }}
        </span>
        <div v-if="!status.hexInstalled" class="flex items-center gap-3 text-tiny">
          <a
            href="https://anoma.ly/hex/"
            target="_blank"
            rel="noopener noreferrer"
            class="font-medium text-accent hover:underline"
            data-testid="settings-hex-download"
          >
            {{ t('settings.transcription.hexDownload') }}
          </a>
          <a
            href="https://github.com/anomalyco/hex/releases"
            target="_blank"
            rel="noopener noreferrer"
            class="text-muted hover:text-ink hover:underline"
          >
            {{ t('settings.transcription.hexReleases') }}
          </a>
        </div>
      </div>
      <div :class="ROW_CLASSES">
        <SettingLabel
          :label="t('settings.transcription.hexPathLabel')"
          :hint="t('settings.transcription.hexPathHint')"
        />
        <div class="flex w-full max-w-sm items-center gap-2">
          <UiInput
            v-model="hexPath"
            mono
            class="min-w-0 flex-1"
            :placeholder="t('settings.transcription.hexPathPlaceholder')"
            data-testid="settings-hex-path"
            @keydown.enter="saveHex"
          />
          <UiButton variant="primary" size="sm" :disabled="!hexDirty" @press="saveHex">
            {{ t('common.save') }}
          </UiButton>
        </div>
      </div>
    </div>

    <div
      v-else-if="status.engine === 'custom-cli'"
      class="flex flex-col gap-2 rounded-md border border-line bg-surface-2/40 p-3"
    >
      <div :class="ROW_CLASSES">
        <SettingLabel
          :label="t('settings.transcription.customCliLabel')"
          :hint="t('settings.transcription.customCliHint')"
        />
        <div class="flex w-full max-w-md items-center gap-2">
          <UiInput
            v-model="customCliCommand"
            mono
            class="min-w-0 flex-1"
            :placeholder="t('settings.transcription.customCliPlaceholder')"
            data-testid="settings-custom-cli-command"
            @keydown.enter="saveCustomCli"
          />
          <UiButton variant="primary" size="sm" :disabled="!customCliDirty" @press="saveCustomCli">
            {{ t('common.save') }}
          </UiButton>
        </div>
      </div>
    </div>

    <div
      v-else-if="status.engine === 'openai-compatible'"
      class="flex flex-col gap-2 rounded-md border border-line bg-surface-2/40 p-3"
    >
      <div class="flex flex-wrap items-center gap-1.5 pb-1">
        <span class="text-tiny text-muted">{{ t('settings.transcription.apiPresetsLabel') }}:</span>
        <button
          v-for="preset in STT_API_PRESETS"
          :key="preset.id"
          type="button"
          class="cursor-pointer rounded-sm border px-2 py-0.5 text-tiny transition-colors"
          :class="
            apiUrl.trim() === preset.apiUrl
              ? 'border-accent bg-accent-soft text-accent'
              : 'border-line bg-surface text-muted hover:text-ink'
          "
          :data-testid="`settings-stt-preset-${preset.id}`"
          @click="applyPreset(preset)"
        >
          {{ preset.label }}
        </button>
      </div>
      <div :class="ROW_CLASSES">
        <SettingLabel :label="t('settings.transcription.apiUrlLabel')" :hint="t('settings.transcription.apiUrlHint')" />
        <UiInput
          v-model="apiUrl"
          mono
          class="w-full max-w-sm"
          placeholder="http://127.0.0.1:8000/v1"
          data-testid="settings-stt-api-url"
          @keydown.enter="saveApi"
        />
      </div>
      <div :class="ROW_CLASSES">
        <SettingLabel :label="t('settings.transcription.apiModelLabel')" />
        <UiInput
          v-model="apiModel"
          mono
          class="w-full max-w-sm"
          placeholder="whisper-1"
          data-testid="settings-stt-api-model"
          @keydown.enter="saveApi"
        />
      </div>
      <div :class="ROW_CLASSES">
        <SettingLabel :label="t('settings.transcription.apiKeyLabel')" :hint="t('settings.transcription.apiKeyHint')" />
        <div class="flex w-full max-w-sm items-center gap-2">
          <UiInput
            v-model="apiKey"
            type="password"
            mono
            class="min-w-0 flex-1"
            placeholder="sk-..."
            data-testid="settings-stt-api-key"
            @keydown.enter="saveApi"
          />
          <UiButton variant="primary" size="sm" :disabled="!apiDirty" @press="saveApi">
            {{ t('common.save') }}
          </UiButton>
        </div>
      </div>
    </div>

    <div
      v-else-if="status.engine === 'deepgram'"
      class="flex flex-col gap-2 rounded-md border border-line bg-surface-2/40 p-3"
    >
      <div :class="ROW_CLASSES">
        <SettingLabel :label="t('settings.transcription.apiModelLabel')" :hint="t('settings.transcription.deepgramModelHint')" />
        <UiInput
          v-model="deepgramModel"
          mono
          class="w-full max-w-sm"
          placeholder="nova-3"
          data-testid="settings-deepgram-model"
          @keydown.enter="saveDeepgram"
        />
      </div>
      <div :class="ROW_CLASSES">
        <SettingLabel :label="t('settings.transcription.apiKeyLabel')" :hint="t('settings.transcription.deepgramKeyHint')" />
        <div class="flex w-full max-w-sm items-center gap-2">
          <UiInput
            v-model="deepgramApiKey"
            type="password"
            mono
            class="min-w-0 flex-1"
            placeholder="dg-..."
            data-testid="settings-deepgram-api-key"
            @keydown.enter="saveDeepgram"
          />
          <UiButton variant="primary" size="sm" :disabled="!deepgramDirty" @press="saveDeepgram">
            {{ t('common.save') }}
          </UiButton>
        </div>
      </div>
    </div>
  </div>
</template>
