<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiSegmented from '../../../ui/UiSegmented.vue'
import UiSelect from '../../../ui/UiSelect.vue'
import UiSwitch from '../../../ui/UiSwitch.vue'
import { languageName } from '../../../i18n'
import { CALL_INTENTS } from '../../team/bar/voiceCall/callIntent'
import { SPOKEN_LANGUAGES, type WhisperLanguage } from '../../transcription/transcriptionApi'
import SettingsSection from '../SettingsSection.vue'
import SettingLabel from '../row/SettingLabel.vue'
import { ERROR_CLASSES, ROW_CLASSES } from '../row/settingRowClasses'
import MicrophoneSettings from './MicrophoneSettings.vue'
import TranscriptionEngineSettings from './TranscriptionEngineSettings.vue'
import WhisperModelList from './WhisperModelList.vue'
import { useWhisperSettings } from './useWhisperSettings'

const GROUP_CLASSES = 'pt-4 pb-1 text-small font-semibold text-muted'

const { t } = useI18n()
const { status, loading, errorMessage, downloadingModel, progress, progressPercent, update, download, remove } =
  useWhisperSettings()

const languageOptions = computed(() => [
  {
    label: t('settings.transcription.langApp', { language: status.value ? languageName(status.value.appLanguage) : '' }),
    value: 'app',
  },
  { label: t('settings.transcription.langAuto'), value: 'auto' },
  ...SPOKEN_LANGUAGES.map((code) => ({ label: languageName(code), value: code })),
])
const intentOptions = computed(() =>
  CALL_INTENTS.map((intent) => ({ label: t(`voiceCall.modes.${intent}`), value: intent })),
)
</script>

<template>
  <SettingsSection
    data-testid="settings-transcription-panel"
    :title="t('settings.sectionNames.transcription')"
    :description="t('settings.transcription.description')"
  >
    <p v-if="errorMessage" role="alert" :class="ERROR_CLASSES">{{ errorMessage }}</p>
    <p v-if="loading" class="text-caption text-muted">{{ t('common.loading') }}</p>

    <template v-if="status">
      <h3 :class="GROUP_CLASSES">{{ t('settings.transcription.engineGroup') }}</h3>
      <TranscriptionEngineSettings :status="status" @save="void update($event)" />

      <template v-if="status.engine === 'whisper'">
        <h3 :class="GROUP_CLASSES">{{ t('settings.transcription.modelsLabel') }}</h3>
        <p v-if="!status.ready" class="pb-2 text-small text-warn">{{ t('settings.transcription.modelNeeded') }}</p>
        <WhisperModelList
          :status="status"
          :downloading="downloadingModel"
          :progress="progress"
          :percent="progressPercent"
          @choose="void update({ model: $event })"
          @download="void download($event)"
          @remove="void remove($event)"
        />
      </template>

      <h3 :class="GROUP_CLASSES">{{ t('settings.transcription.microphoneGroup') }}</h3>
      <MicrophoneSettings
        :microphone-id="status.microphoneId"
        :ready="status.ready"
        @choose="void update({ microphoneId: $event })"
      />

      <h3 :class="GROUP_CLASSES">{{ t('settings.transcription.dictationGroup') }}</h3>
      <div :class="ROW_CLASSES">
        <SettingLabel :label="t('settings.transcription.languageLabel')" :hint="t('settings.transcription.languageHint')" />
        <UiSelect
          :model-value="status.language"
          :options="languageOptions"
          :label="t('settings.transcription.languageLabel')"
          data-testid="settings-spoken-language"
          @update:model-value="void update({ language: $event as WhisperLanguage })"
        />
      </div>
      <div :class="ROW_CLASSES">
        <SettingLabel :label="t('settings.transcription.livePreviewLabel')" :hint="t('settings.transcription.livePreviewHint')" />
        <UiSwitch
          :model-value="status.livePreview"
          :label="t('settings.transcription.livePreviewLabel')"
          @update:model-value="void update({ livePreview: $event })"
        />
      </div>

      <h3 :class="GROUP_CLASSES">{{ t('settings.transcription.callGroup') }}</h3>
      <div :class="ROW_CLASSES">
        <SettingLabel :label="t('settings.transcription.callModeLabel')" :hint="t(`voiceCall.modeHints.${status.callIntent}`)" />
        <UiSegmented
          :model-value="status.callIntent"
          :options="intentOptions"
          :label="t('settings.transcription.callModeLabel')"
          data-testid="settings-call-mode"
          @update:model-value="void update({ callIntent: $event })"
        />
      </div>
    </template>
  </SettingsSection>
</template>
