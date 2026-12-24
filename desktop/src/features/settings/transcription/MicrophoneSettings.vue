<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import UiSelect from '../../../ui/UiSelect.vue'
import VoiceWaveform from '../../team/bar/voiceCall/VoiceWaveform.vue'
import DictationWordStream from '../../transcription/DictationWordStream.vue'
import MicrophoneSilenceHelp from '../../transcription/MicrophoneSilenceHelp.vue'
import { useMicrophones } from '../../transcription/useMicrophones'
import { useVoiceRecorder } from '../../transcription/useVoiceRecorder'
import SettingLabel from '../row/SettingLabel.vue'
import { ERROR_CLASSES, ROW_CLASSES } from '../row/settingRowClasses'

const SYSTEM_DEFAULT = ''

const props = defineProps<{ microphoneId: string; ready: boolean }>()
const emit = defineEmits<{ choose: [string] }>()

const { t } = useI18n()
const { microphones, listed, refresh } = useMicrophones()
const voice = useVoiceRecorder()
const transcript = ref<string | null>(null)

const recording = computed(() => voice.state.value === 'recording')
const missing = computed(
  () =>
    listed.value &&
    props.microphoneId !== SYSTEM_DEFAULT &&
    !microphones.value.some((microphone) => microphone.id === props.microphoneId),
)
const options = computed(() => [
  { label: t('settings.transcription.microphoneDefault'), value: SYSTEM_DEFAULT },
  ...microphones.value.map((microphone) => ({ label: microphone.label, value: microphone.id })),
  ...(missing.value ? [{ label: t('settings.transcription.microphoneMissing'), value: props.microphoneId }] : []),
])
const hint = computed(() => {
  if (missing.value) return t('settings.transcription.microphoneMissingHint')
  if (listed.value && microphones.value.length === 0) return t('settings.transcription.microphoneUnlistedHint')
  return t('settings.transcription.microphoneHint')
})
const testLabel = computed(() => {
  if (recording.value) return t('transcription.mic.stop')
  if (voice.state.value === 'transcribing') return t('transcription.mic.transcribing')
  return t('settings.transcription.testButton')
})

function choose(id: string | undefined): void {
  // A gravação em curso usa o microfone anterior: o teste recomeça com o novo.
  voice.cancel()
  emit('choose', id ?? SYSTEM_DEFAULT)
}

async function toggleTest(): Promise<void> {
  if (recording.value) {
    transcript.value = await voice.stop()
    return
  }
  transcript.value = null
  // A permissão dada no primeiro teste libera os nomes dos microfones.
  if (await voice.start()) await refresh()
}
</script>

<template>
  <div :class="ROW_CLASSES">
    <SettingLabel :label="t('settings.transcription.microphoneLabel')" :hint="hint" />
    <UiSelect
      class="max-w-72"
      :model-value="microphoneId"
      :options="options"
      :label="t('settings.transcription.microphoneLabel')"
      data-testid="settings-microphone"
      @update:model-value="choose"
    />
  </div>
  <div :class="ROW_CLASSES">
    <SettingLabel
      :label="t('settings.transcription.testTitle')"
      :hint="ready ? t('settings.transcription.testHint') : t('settings.transcription.testNeedsModel')"
    />
    <VoiceWaveform v-if="recording" :level="voice.audioLevel.value" />
    <UiButton
      :variant="recording ? 'danger' : 'quiet'"
      size="sm"
      :disabled="!ready || voice.state.value === 'transcribing'"
      data-testid="settings-microphone-test"
      @press="void toggleTest()"
    >
      {{ testLabel }}
    </UiButton>
    <div
      v-if="voice.liveWords.value.length > 0 || transcript !== null"
      class="basis-full rounded-md border border-line bg-surface-2 px-3 py-2 text-label text-ink"
      data-testid="settings-microphone-transcript"
    >
      <DictationWordStream v-if="voice.liveWords.value.length > 0" :words="voice.liveWords.value" />
      <span v-else>{{ transcript || t('settings.transcription.testEmpty') }}</span>
    </div>
    <MicrophoneSilenceHelp v-if="voice.noSignal.value" class="basis-full" />
    <p v-if="voice.error.value" role="alert" class="basis-full" :class="ERROR_CLASSES">{{ voice.error.value }}</p>
  </div>
</template>
