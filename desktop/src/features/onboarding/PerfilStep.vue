<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import VokiaMascot from '../brand/VokiaMascot.vue'
import UserAvatarPicker from '../profile/UserAvatarPicker.vue'
import UserNameField from '../profile/UserNameField.vue'
import { useProfileDraft } from '../profile/useProfileDraft'
import StepHeading from './steps/StepHeading.vue'

const MASCOT_SIZE = 60

const { t } = useI18n()
const draft = useProfileDraft()
</script>

<template>
  <div class="flex w-full flex-col items-center gap-5">
    <StepHeading
      :title="t('onboarding.welcome.title')"
      :text="t('onboarding.welcome.text')"
    >
      <template #mascot>
        <VokiaMascot look="feliz" :size="MASCOT_SIZE" />
      </template>
    </StepHeading>

    <div class="flex w-full max-w-120 flex-col items-center gap-4">
      <UserNameField />
      <UserAvatarPicker />
      <p v-if="draft.error" role="alert" class="text-small text-danger">{{ draft.error }}</p>
    </div>
  </div>
</template>
