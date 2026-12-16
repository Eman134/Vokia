<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiSelect from '../../../ui/UiSelect.vue'
import { EFFORT_LEVEL_LABEL, EFFORT_LEVEL_OPTIONS, FALLBACK_PROVIDER_LABEL } from '../agentFormCopy'
import { LABEL_CLASSES } from './formClasses'
import type { AgentForm } from './useAgentForm'

const props = defineProps<{ form: AgentForm }>()
const { t } = useI18n()
const form = props.form
const root = ref<HTMLElement>()

// Vazio é "usar a reserva global"; os demais são os provedores que o agente pode usar.
const options = computed(() => [
  { label: t('agents.form.useGlobalFallback'), value: '' },
  ...form.choice.compatiblePresets.value.map((candidate) => ({ label: candidate.label, value: candidate.id })),
])

defineExpose({ scrollIntoView: () => root.value?.scrollIntoView({ behavior: 'smooth', block: 'nearest' }) })
</script>

<template>
  <div ref="root" class="grid grid-cols-1 gap-3 sm:grid-cols-2">
    <label class="flex min-w-0 flex-col gap-1.5">
      <span :class="LABEL_CLASSES">{{ FALLBACK_PROVIDER_LABEL }}</span>
      <UiSelect v-model="form.fallbackCli.value" data-testid="agent-fallback-provider" :options="options" :label="FALLBACK_PROVIDER_LABEL" />
    </label>
    <label v-if="form.fallbackCli.value !== ''" class="flex min-w-0 flex-col gap-1.5">
      <span :class="LABEL_CLASSES">{{ EFFORT_LEVEL_LABEL }}</span>
      <UiSelect v-model="form.fallbackTier.value" :options="EFFORT_LEVEL_OPTIONS" :label="EFFORT_LEVEL_LABEL" />
    </label>
  </div>
</template>
