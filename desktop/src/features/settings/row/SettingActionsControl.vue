<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import { useUpdater } from '../../updater/useUpdater'
import type { SettingsAction } from '../configuracoesSample'
import { CHECK_UPDATES_ACTION, useSettingActions } from './settingActions'
import { ERROR_CLASSES, STACK_CLASSES } from './settingRowClasses'

const props = defineProps<{ actions: readonly SettingsAction[] }>()

const { t } = useI18n()
const updater = useUpdater()
const actions = useSettingActions()
const checksUpdates = computed(() => props.actions.some((action) => action.id === CHECK_UPDATES_ACTION))
const labelOf = (action: SettingsAction) => (action.id === CHECK_UPDATES_ACTION && updater.checking ? t('settings.checking') : action.label)
</script>

<template>
  <div :class="STACK_CLASSES">
    <div class="flex flex-wrap items-center justify-end gap-2">
      <UiButton v-for="action in props.actions" :key="action.label" :variant="action.variant" size="sm" :disabled="actions.disabled(action)" @press="actions.run(action)">
        {{ labelOf(action) }}
      </UiButton>
    </div>
    <template v-if="checksUpdates">
      <p v-if="updater.checkError" role="alert" :class="ERROR_CLASSES">{{ updater.checkError }}</p>
      <p v-else-if="updater.readyText" class="text-small text-ok">{{ updater.readyText }}</p>
      <p v-else-if="updater.upToDate" class="text-small text-muted">{{ t('settings.upToDate') }}</p>
    </template>
  </div>
</template>
