<script setup lang="ts">
import { computed, onMounted } from 'vue'
import { useI18n } from 'vue-i18n'
import UiSegmented from '../../../ui/UiSegmented.vue'
import { ECONOMY_AUTO_MODES, ECONOMY_LEVELS, useEconomy } from '../../usage/useEconomy'
import { ERROR_CLASSES, STACK_CLASSES } from './settingRowClasses'

const props = defineProps<{ field: 'level' | 'auto' }>()

const { t } = useI18n()
const economy = useEconomy()
const options = computed(() =>
  props.field === 'level'
    ? ECONOMY_LEVELS.map((value) => ({ label: t(`economy.level.${value}.label`), value }))
    : ECONOMY_AUTO_MODES.map((value) => ({ label: t(`settings.economyAuto.${value}`), value })),
)

function choose(value: string): void {
  if (props.field === 'level') void economy.setLevel(value as (typeof ECONOMY_LEVELS)[number])
  else void economy.setAuto(value as (typeof ECONOMY_AUTO_MODES)[number])
}

onMounted(() => void economy.load())
</script>

<template>
  <div :class="STACK_CLASSES">
    <UiSegmented
      :options="options"
      :model-value="field === 'level' ? economy.level : economy.auto"
      :label="field === 'level' ? t('settings.economyLevelLabel') : t('settings.economyAutoLabel')"
      :data-testid="`economy-${field}-segmented`"
      @update:model-value="choose"
    />
    <p v-if="field === 'level' && economy.error" role="alert" :class="ERROR_CLASSES">{{ economy.error }}</p>
  </div>
</template>
