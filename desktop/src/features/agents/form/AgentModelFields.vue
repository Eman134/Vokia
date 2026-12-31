<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiCombobox from '../../../ui/UiCombobox.vue'
import UiSegmented from '../../../ui/UiSegmented.vue'
import UiSelect from '../../../ui/UiSelect.vue'
import { DEFAULT_PROVIDER_LABEL, EFFORT_LEVEL_LABEL, EFFORT_LEVEL_OPTIONS, MODEL_LABEL } from '../agentFormCopy'
import AgentEconomyModelField from '../AgentEconomyModelField.vue'
import { LABEL_CLASSES } from './formClasses'
import type { AgentModelChoice } from './useAgentModelChoice'

const props = defineProps<{ choice: AgentModelChoice }>()
const { t } = useI18n()
const choice = props.choice

const modeOptions = computed(() => [
  { label: t('providers.modeByTier'), value: 'tier' },
  { label: t('providers.modeSpecificModel'), value: 'custom' },
])
</script>

<template>
  <div class="flex flex-col gap-1.5">
    <div class="flex items-center justify-between gap-2">
      <span :class="LABEL_CLASSES">{{ DEFAULT_PROVIDER_LABEL }}</span>
      <button
        type="button"
        data-testid="agent-open-model-picker"
        :class="['cursor-pointer rounded-sm px-1.5 py-0.5 text-small font-medium text-accent hover:bg-hover', INK_FOCUS_CLASSES]"
        @click="choice.pickerOpen.value = true"
      >
        {{ t('agents.form.openCatalog') }}
      </button>
    </div>
    <UiSelect v-model="choice.cli.value" data-testid="agent-default-provider" :options="choice.cliOptions.value" :label="DEFAULT_PROVIDER_LABEL" />
    <p v-if="choice.isBuiltin && !choice.supportsPerCommandPermissions.value" class="text-small text-muted">{{ t('agents.form.sandboxHint') }}</p>
  </div>

  <div class="flex flex-col gap-2">
    <div class="flex flex-wrap items-center justify-between gap-2">
      <span :class="LABEL_CLASSES">{{ EFFORT_LEVEL_LABEL }}</span>
      <UiSegmented v-model="choice.modelMode.value" :options="modeOptions" :label="EFFORT_LEVEL_LABEL" />
    </div>

    <template v-if="choice.modelMode.value === 'tier'">
      <UiSelect v-model="choice.modelTier.value" data-testid="agent-tier-select" :options="EFFORT_LEVEL_OPTIONS" :label="EFFORT_LEVEL_LABEL" />
      <p v-if="choice.resolvedTierModel.value" class="text-small text-muted">
        {{ t('agents.form.resolvesTo') }} <span class="font-mono text-ink">{{ choice.resolvedTierModel.value }}</span>
      </p>
    </template>
    <template v-else>
      <label class="flex flex-col gap-1.5">
        <span :class="LABEL_CLASSES">{{ MODEL_LABEL }}</span>
        <UiCombobox
          v-model="choice.model.value"
          data-testid="agent-model-combobox"
          :options="choice.modelOptions.value"
          :loading="choice.discovering.value"
          :show-refresh="true"
          :refresh-label="t('agents.form.refreshModels')"
          :placeholder="t('agents.form.modelPlaceholder')"
          @refresh="choice.refreshModels()"
        />
      </label>
      <p v-if="choice.discoverError.value" class="text-small text-warn-text">{{ choice.discoverError.value }}</p>
    </template>

    <div v-if="choice.effortOptions.value.length > 0" data-testid="agent-reasoning-effort" class="flex flex-wrap items-center justify-between gap-2 pt-1">
      <span :class="LABEL_CLASSES">{{ t('agents.form.reasoningEffort') }}</span>
      <UiSegmented v-model="choice.effortValue.value" :options="choice.effortOptions.value" :label="t('agents.form.reasoningEffort')" />
    </div>

    <AgentEconomyModelField
      variant="field"
      :economy-model="choice.economyModel.value"
      @pick="choice.economyPickerOpen.value = true"
      @clear="choice.clearEconomyModel()"
    />
  </div>
</template>
