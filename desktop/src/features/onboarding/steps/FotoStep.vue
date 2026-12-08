<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import UserAvatarPicker from '../../profile/UserAvatarPicker.vue'
import { useProfileDraft } from '../../profile/useProfileDraft'
import StepHeading from './StepHeading.vue'

const { t } = useI18n()
const draft = useProfileDraft()
</script>

<template>
  <div class="flex w-full flex-col items-center gap-8">
    <StepHeading :title="t('onboarding.foto.title')" :text="t('onboarding.foto.text')" />
    <UserAvatarPicker />
    <p v-if="draft.error" role="alert" class="text-small text-danger">{{ draft.error }}</p>
  </div>
</template>
