<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { ReasoningEffort } from '../../team/teamApi'
import { tierEffortLevels, tierEffortOf, withTierEffort } from '../catalog/tierEffort'
import type { ProviderConfig } from '../providersApi'
import EffortSlider from './EffortSlider.vue'

const MIN_LEVELS = 2

const props = defineProps<{ provider: ProviderConfig; tierLabel: string }>()
const model = defineModel<string>('model', { required: true })
const effort = defineModel<ReasoningEffort | null>('effort', { required: true })

const { t } = useI18n()
const levels = computed(() => tierEffortLevels(props.provider, model.value))
const current = computed(() => tierEffortOf(props.provider, { model: model.value, effort: effort.value }))

function pick(level: ReasoningEffort): void {
  const next = withTierEffort(props.provider, model.value, level)
  model.value = next.model
  effort.value = next.effort
}
</script>

<template>
  <EffortSlider
    v-if="current && levels.length >= MIN_LEVELS"
    inline
    :levels="levels"
    :model-value="current"
    :label="t('providers.tierEffort', { tier: tierLabel })"
    @change="pick"
  />
</template>
