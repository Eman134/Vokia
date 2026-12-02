<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import VokiaMascot from '../../brand/VokiaMascot.vue'
import StepHeading from './StepHeading.vue'

const MASCOT_SIZE = 84
const { t } = useI18n()
</script>

<template>
  <div class="flex w-full flex-col gap-7">
    <StepHeading
      :title="t('onboarding.welcome.title')"
      :note="t('onboarding.welcome.note')"
      :text="t('onboarding.welcome.text')"
    >
      <template #mascot>
        <VokiaMascot look="feliz" :size="MASCOT_SIZE" />
      </template>
    </StepHeading>
  </div>
</template>
