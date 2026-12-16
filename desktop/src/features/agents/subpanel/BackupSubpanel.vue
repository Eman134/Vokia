<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiButton from '../../../ui/UiButton.vue'
import UiSegmented from '../../../ui/UiSegmented.vue'
import UiSelect from '../../../ui/UiSelect.vue'
import type { AgentBackupMode, LlmTarget, ModelTier } from '../../team/teamApi'
import { useRoster } from '../../team/useRoster'
import { ROW_BUTTON_CLASSES, ROW_CLASSES, type AgentPatch, type SubpanelProps } from './subpanelTypes'

const DEFAULT_BACKUP_MODE: AgentBackupMode = 'global'

const props = defineProps<SubpanelProps>()
const emit = defineEmits<{ patch: [changes: AgentPatch] }>()
const { t } = useI18n()
const roster = useRoster()
const newCli = ref('')
const newTier = ref<ModelTier>('intermediate')

const modeOptions = computed<{ label: string; value: AgentBackupMode }[]>(() => [
  { label: t('agents.panel.backupGlobal'), value: 'global' },
  { label: t('agents.panel.backupAsk'), value: 'ask' },
  { label: t('agents.subpanel.backupAuto'), value: 'auto' },
])
const tierOptions = computed<{ label: string; value: ModelTier }[]>(() => [
  { label: t('providers.tierBasic'), value: 'basic' },
  { label: t('providers.tierIntermediate'), value: 'intermediate' },
  { label: t('providers.tierAdvanced'), value: 'advanced' },
])
const providerOptions = computed(() => roster.presets.map((preset) => ({ label: preset.label, value: preset.id })))
const locked = computed(() => props.saving || props.agent.builtin)

function setFallback(next: LlmTarget[]): void {
  emit('patch', { fallback: next })
}

// O modelo de reserva é o da camada escolhida no provedor, ou o padrão dele quando a camada não tem modelo.
function add(): void {
  if (!newCli.value) return
  const preset = roster.presets.find((candidate) => candidate.id === newCli.value)
  const model = preset?.tiers?.[newTier.value]?.trim() || preset?.defaultModel || ''
  setFallback([...props.agent.fallback, { cli: newCli.value, modelTier: newTier.value, model }])
}

function remove(index: number): void {
  setFallback(props.agent.fallback.filter((_, position) => position !== index))
}

function move(index: number, delta: -1 | 1): void {
  const target = index + delta
  if (target < 0 || target >= props.agent.fallback.length) return
  const next = [...props.agent.fallback]
  const [item] = next.splice(index, 1)
  next.splice(target, 0, item)
  setFallback(next)
}
</script>

<template>
  <div class="flex flex-col gap-4">
    <div class="flex flex-col gap-1.5">
      <span class="text-label font-medium text-muted">{{ t('agents.subpanel.failoverPolicy') }}</span>
      <UiSegmented
        :label="t('agents.subpanel.failoverPolicy')"
        :model-value="agent.backupMode ?? DEFAULT_BACKUP_MODE"
        :options="modeOptions"
        :disabled="saving"
        @update:model-value="emit('patch', { backupMode: $event as AgentBackupMode })"
      />
    </div>

    <div class="flex flex-col gap-2">
      <span class="text-label font-medium text-muted">{{ t('agents.subpanel.backupOrder') }}</span>
      <p v-if="agent.fallback.length === 0" class="text-caption text-muted">{{ t('agents.subpanel.noBackupModels') }}</p>
      <ul v-else class="flex flex-col gap-1.5">
        <li v-for="(item, index) in agent.fallback" :key="`${item.cli}-${index}`" :class="ROW_CLASSES">
          <span class="truncate font-medium text-ink">
            {{ index + 1 }}. {{ item.cli }} · {{ item.model || item.modelTier || t('agents.subpanel.defaultModelFallback') }}
          </span>
          <span class="flex items-center gap-1">
            <button
              type="button"
              :class="[ROW_BUTTON_CLASSES, INK_FOCUS_CLASSES, 'text-muted hover:text-ink']"
              :disabled="index === 0 || locked"
              :aria-label="t('agents.subpanel.moveUp')"
              @click="move(index, -1)"
            >
              &uarr;
            </button>
            <button
              type="button"
              :class="[ROW_BUTTON_CLASSES, INK_FOCUS_CLASSES, 'text-muted hover:text-ink']"
              :disabled="index === agent.fallback.length - 1 || locked"
              :aria-label="t('agents.subpanel.moveDown')"
              @click="move(index, 1)"
            >
              &darr;
            </button>
            <button
              type="button"
              :class="[ROW_BUTTON_CLASSES, INK_FOCUS_CLASSES, 'text-danger']"
              :disabled="locked"
              :aria-label="t('agents.subpanel.removeBackup')"
              @click="remove(index)"
            >
              &times;
            </button>
          </span>
        </li>
      </ul>

      <div v-if="!agent.builtin" class="flex flex-wrap items-end gap-2 pt-1">
        <label class="flex min-w-28 flex-1 flex-col gap-1">
          <span class="text-small text-muted">{{ t('agents.subpanel.providerLabel') }}</span>
          <UiSelect v-model="newCli" :options="providerOptions" :label="t('agents.subpanel.providerReserveAria')" />
        </label>
        <label class="flex min-w-28 flex-1 flex-col gap-1">
          <span class="text-small text-muted">{{ t('agents.subpanel.tierLabel') }}</span>
          <UiSelect v-model="newTier" :options="tierOptions" :label="t('agents.subpanel.tierReserveAria')" />
        </label>
        <UiButton variant="quiet" size="sm" :disabled="saving" @press="add">{{ t('common.add') }}</UiButton>
      </div>
    </div>
  </div>
</template>
