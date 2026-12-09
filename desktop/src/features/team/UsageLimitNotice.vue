<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import { useUsageLimit } from '../usage/useUsageLimit'

const { t } = useI18n()
const usageLimit = useUsageLimit()
</script>

<template>
  <div
    v-if="usageLimit.visible && usageLimit.resumable"
    class="flex items-center gap-2 text-body"
    data-testid="usage-limit-notice"
  >
    <UiButton
      variant="quiet"
      size="sm"
      data-testid="usage-limit-resume"
      @press="usageLimit.resume()"
    >
      {{ t('team.usageLimit.resume') }}
    </UiButton>
  </div>
</template>
