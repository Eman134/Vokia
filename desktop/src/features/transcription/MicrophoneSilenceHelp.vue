<script setup lang="ts">
import { useI18n } from 'vue-i18n'

const { t } = useI18n()
</script>

<template>
  <div role="status" data-testid="mic-silence-help">
    <p class="text-caption font-semibold text-danger">{{ t('transcription.silence.title') }}</p>
    <p class="mt-1 text-tiny text-muted">{{ t('transcription.silence.intro') }}</p>
    <ol class="mt-1.5 flex list-decimal flex-col gap-1 pl-4 text-tiny text-ink">
      <li>{{ t('transcription.silence.stepMute') }}</li>
      <li>{{ t('transcription.silence.stepSystem') }}</li>
      <li>{{ t('transcription.silence.stepCable') }}</li>
    </ol>
  </div>
</template>
