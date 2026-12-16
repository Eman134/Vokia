<script setup lang="ts">
import { computed, onMounted } from 'vue'
import { useI18n } from 'vue-i18n'
import packageJson from '../../../../package.json'
import { useUpdater } from '../../updater/useUpdater'
import { ERROR_CLASSES, STACK_CLASSES } from './settingRowClasses'

const IDLE_STATUS = 'idle'

const { t } = useI18n()
const updater = useUpdater()
const statusText = computed(() => {
  if (updater.checking) return t('settings.checking')
  return updater.readyText ?? (updater.status === IDLE_STATUS ? t('settings.upToDate') : updater.status)
})

onMounted(() => void updater.ensureVersion())
</script>

<template>
  <div :class="STACK_CLASSES">
    <div class="flex items-baseline gap-1.5">
      <b class="text-control text-ink">{{ updater.currentVersion ?? packageJson.version }}</b>
      <span class="text-small text-muted">{{ statusText }}</span>
    </div>
    <p v-if="updater.checkError" role="alert" :class="ERROR_CLASSES">{{ updater.checkError }}</p>
  </div>
</template>
