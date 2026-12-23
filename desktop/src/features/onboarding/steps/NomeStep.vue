<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import VokiaMascot from '../../brand/VokiaMascot.vue'
import UserNameField from '../../profile/UserNameField.vue'
import { useProfileDraft } from '../../profile/useProfileDraft'
import { USER_NAME_MAX_CHARS, USER_NAME_MIN_CHARS } from '../../profile/useUserProfile'
import StepHeading from './StepHeading.vue'

const MASCOT_SIZE = 72

const { t } = useI18n()
const draft = useProfileDraft()
</script>

<template>
  <div class="flex w-full flex-col items-center gap-8">
    <StepHeading :title="t('onboarding.name.title')" :text="t('onboarding.name.text', { min: USER_NAME_MIN_CHARS, max: USER_NAME_MAX_CHARS })" />
    <div class="flex w-full max-w-120 flex-col items-center gap-4">
      <VokiaMascot look="feliz" :size="MASCOT_SIZE" />
      <UserNameField />
      <p v-if="draft.error" role="alert" class="text-small text-danger">{{ draft.error }}</p>
    </div>
  </div>
</template>
