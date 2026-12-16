<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import UiProgress from '../../../ui/UiProgress.vue'
import { useUsage } from '../../usage/useUsage'
import { primaryWindowsOf, providerDisplayName, renewsLabel } from '../../usage/usagePlans'

const { t } = useI18n()
const usage = useUsage()
</script>

<template>
  <div class="flex flex-col gap-3 border-t border-line py-3">
    <template v-if="usage.providerList.length > 0">
      <template v-for="provider in usage.providerList" :key="provider.providerId">
        <div v-for="window in primaryWindowsOf(provider)" :key="`${provider.providerId}-${window.label}`" class="flex flex-col gap-1.5">
          <div class="flex items-baseline gap-2">
            <span class="text-control">{{ providerDisplayName(provider) }} · {{ window.label }}</span>
            <span class="ml-auto text-caption text-muted">{{ window.percent }}% · {{ renewsLabel(window.resetsAt, Date.now()) }}</span>
          </div>
          <UiProgress :value="window.percent" />
        </div>
      </template>
    </template>
    <p v-else class="text-caption text-muted">{{ t('settings.noPlanUsage') }}</p>
  </div>
</template>
