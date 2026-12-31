<script setup lang="ts">
import { computed } from 'vue'
import { Info, X } from 'lucide-vue-next'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiIcon from '../../ui/UiIcon.vue'
import UiTooltip from '../../ui/UiTooltip.vue'
import { EFFORT_LABELS, normalizeReasoningEffort } from '../providers/providerModelCatalog'
import type { LlmTarget } from '../team/teamApi'
import { useRoster } from '../team/useRoster'
import { formatProviderLabel } from './agentPicker'
import { LABEL_CLASSES } from './form/formClasses'
import { ECONOMY_ICON_PATH } from '../usage/economyIcon'

const props = withDefaults(
  defineProps<{
    economyModel?: LlmTarget | null
    disabled?: boolean
    variant?: 'row' | 'field'
  }>(),
  {
    economyModel: null,
    disabled: false,
    variant: 'row',
  },
)

const emit = defineEmits<{
  pick: []
  clear: []
}>()

const { t } = useI18n()
const roster = useRoster()

const hasEconomyModel = computed(() => Boolean(props.economyModel?.cli?.trim()))

const summary = computed(() => {
  const target = props.economyModel
  if (!target?.cli?.trim()) return t('agents.panel.economyModelSame')
  const preset = roster.presets.find((candidate) => candidate.id === target.cli)
  const providerLabel = formatProviderLabel(target.cli, roster.presets)
  const modelName =
    target.model?.trim() ||
    (target.modelTier ? preset?.tiers?.[target.modelTier]?.trim() : '') ||
    preset?.defaultModel?.trim() ||
    ''
  const effort = normalizeReasoningEffort(target.reasoningEffort)
  const effortText = effort ? ` · ${EFFORT_LABELS[effort]}` : ''
  return modelName ? `${providerLabel} · ${modelName}${effortText}` : providerLabel
})

const CLEAR_BUTTON_CLASSES =
  `inline-flex size-6 shrink-0 cursor-pointer items-center justify-center rounded-sm text-muted transition-colors hover:bg-hover hover:text-ink disabled:cursor-not-allowed disabled:opacity-40 ${INK_FOCUS_CLASSES}`
</script>

<template>
  <div
    v-if="variant === 'row'"
    data-testid="agent-economy-model-field"
    class="flex w-full min-w-0 items-center"
  >
    <button
      type="button"
      data-testid="agent-economy-model-trigger"
      :disabled="disabled"
      :aria-label="`${t('agents.panel.economyModelLabel')}: ${summary}`"
      :class="[
        'flex min-w-0 flex-1 cursor-pointer items-center justify-between gap-3 px-3.5 py-2.5 text-left transition-colors hover:bg-surface-2 disabled:cursor-not-allowed disabled:opacity-50',
        INK_FOCUS_CLASSES,
      ]"
      @click="emit('pick')"
    >
      <span class="flex shrink-0 items-center gap-1.5">
        <UiIcon :path="ECONOMY_ICON_PATH" :size="14" class="shrink-0" :class="hasEconomyModel ? 'text-ok' : 'text-muted'" />
        <span class="whitespace-nowrap text-control font-medium text-ink">{{ t('agents.panel.economyModelLabel') }}</span>
      </span>
      <span class="flex min-w-0 flex-1 items-center justify-end gap-2">
        <span class="min-w-0 truncate text-caption" :class="hasEconomyModel ? 'text-ink' : 'text-muted'" :title="summary">
          {{ summary }}
        </span>
        <span class="shrink-0 text-caption text-faint" aria-hidden="true">&#8964;</span>
      </span>
    </button>
    <UiTooltip v-if="hasEconomyModel" :text="t('agents.panel.economyModelClear')" class="mr-2 shrink-0">
      <button
        type="button"
        data-testid="agent-economy-model-clear"
        :disabled="disabled"
        :aria-label="t('agents.panel.economyModelClear')"
        :class="CLEAR_BUTTON_CLASSES"
        @click.stop="emit('clear')"
      >
        <UiIcon :icon="X" :size="13" />
      </button>
    </UiTooltip>
  </div>

  <div v-else data-testid="agent-economy-model-field" class="flex flex-col gap-1.5 pt-1">
    <div class="flex items-center gap-1.5">
      <UiIcon :path="ECONOMY_ICON_PATH" :size="14" class="shrink-0" :class="hasEconomyModel ? 'text-ok' : 'text-muted'" />
      <span :class="LABEL_CLASSES">{{ t('agents.panel.economyModelLabel') }}</span>
      <UiTooltip :text="t('agents.panel.economyModelHint')">
        <UiIcon :icon="Info" :size="13" class="shrink-0 text-faint" />
      </UiTooltip>
    </div>
    <div class="flex min-w-0 items-center rounded-md border border-line bg-surface">
      <button
        type="button"
        data-testid="agent-economy-model-trigger"
        :disabled="disabled"
        :aria-label="`${t('agents.panel.economyModelLabel')}: ${summary}`"
        :class="[
          'flex min-w-0 flex-1 cursor-pointer items-center justify-between gap-2 rounded-md px-3 py-2 text-left text-caption transition-colors hover:bg-surface-2 disabled:cursor-not-allowed disabled:opacity-50',
          INK_FOCUS_CLASSES,
        ]"
        @click="emit('pick')"
      >
        <span class="truncate" :class="hasEconomyModel ? 'text-ink' : 'text-muted'">{{ summary }}</span>
        <span class="shrink-0 text-caption text-faint" aria-hidden="true">&#8964;</span>
      </button>
      <UiTooltip v-if="hasEconomyModel" :text="t('agents.panel.economyModelClear')" class="mr-1.5 shrink-0">
        <button
          type="button"
          data-testid="agent-economy-model-clear"
          :disabled="disabled"
          :aria-label="t('agents.panel.economyModelClear')"
          :class="CLEAR_BUTTON_CLASSES"
          @click.stop="emit('clear')"
        >
          <UiIcon :icon="X" :size="13" />
        </button>
      </UiTooltip>
    </div>
  </div>
</template>
