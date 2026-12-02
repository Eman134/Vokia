<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import VokiaMascot from '../../brand/VokiaMascot.vue'
import { useUserProfile } from '../../profile/useUserProfile'
import StepHeading from './StepHeading.vue'

const MASCOT_SIZE = 92

const { t } = useI18n()
const profile = useUserProfile()
const title = computed(() => (profile.name ? t('onboarding.ready.titleNamed', { name: profile.name }) : t('onboarding.ready.title')))
</script>

<template>
  <div class="flex w-full flex-col gap-7">
    <StepHeading
      :title="title"
      :text="t('onboarding.ready.text')"
    >
      <template #mascot>
        <VokiaMascot look="animado" :size="MASCOT_SIZE" />
      </template>
    </StepHeading>
  </div>
</template>
