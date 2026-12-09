<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { invoke } from '@tauri-apps/api/core'
import { useNavigation } from '../../shell/useNavigation'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiButton from '../../ui/UiButton.vue'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import { listProviders, type ProviderWithStatus } from '../providers/providersApi'
import { useRoster } from '../team/useRoster'

const props = defineProps<{
  open: boolean
  errorMessage: string
  agentId?: string
}>()

const emit = defineEmits<{
  close: []
  applied: [model: string]
}>()

const { t } = useI18n()
const navigation = useNavigation()
const roster = useRoster()
const targetAgent = ref('')
const selectedModel = ref('')
const saving = ref(false)
const loadingModels = ref(false)
const saveError = ref('')
const providers = ref<ProviderWithStatus[]>([])

const parsedErrorModels = computed<string[]>(() => {
  const marker = 'Available models:'
  const idx = props.errorMessage.indexOf(marker)
  if (idx === -1) return []
  const raw = props.errorMessage.slice(idx + marker.length).trim()
  const byLines = raw
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter((line) => line !== '' && !line.toLowerCase().startsWith('nesse caso'))
  if (byLines.length > 1) return byLines
  const matches = raw.match(/[A-Z][A-Za-z0-9.\s]+?\([^)]+\)/g)
  return matches ? matches.map((m) => m.trim()) : []
})

interface ModelChoice {
  value: string
  label: string
  cli: string
}

const modelChoices = computed<ModelChoice[]>(() => {
  const seen = new Set<string>()
  const out: ModelChoice[] = []
  for (const provider of providers.value) {
    if (!provider.installed && provider.models.length === 0) continue
    for (const model of provider.models) {
      const key = `${provider.id}:${model}`
      if (seen.has(key)) continue
      seen.add(key)
      out.push({
        value: key,
        label: `${provider.label} · ${model}`,
        cli: provider.id,
      })
    }
  }
  for (const model of parsedErrorModels.value) {
    const key = `antigravity:${model}`
    if (seen.has(key)) continue
    seen.add(key)
    out.push({
      value: key,
      label: `antigravity · ${model}`,
      cli: 'antigravity',
    })
  }
  return out
})

async function loadDynamicModels(): Promise<void> {
  loadingModels.value = true
  try {
    providers.value = await listProviders()
  } catch {
    providers.value = []
  } finally {
    loadingModels.value = false
    if (!selectedModel.value && modelChoices.value.length > 0) {
      selectedModel.value = modelChoices.value[0]!.value
    }
  }
}

watch(
  () => props.open,
  (isOpen) => {
    if (!isOpen) return
    saveError.value = ''
    targetAgent.value = props.agentId || roster.agents[0]?.id || 'ember'
    void loadDynamicModels()
  },
  { immediate: true },
)

async function applyModel(): Promise<void> {
  const choice = modelChoices.value.find((m) => m.value === selectedModel.value)
  if (!choice) return
  const modelName = choice.value.slice(choice.cli.length + 1)
  saving.value = true
  saveError.value = ''
  try {
    await invoke('set_temporary_override', {
      agent: targetAgent.value || props.agentId || 'ember',
      cli: choice.cli,
      model: modelName,
    })
    emit('applied', modelName)
    emit('close')
    navigation.goTo('agentes')
  } catch (err) {
    saveError.value = String(err)
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <div
    v-if="open"
    class="fixed inset-0 z-50 flex items-center justify-center bg-overlay p-4"
    role="dialog"
    aria-modal="true"
    @mousedown.self="emit('close')"
    @keydown.esc.window="emit('close')"
  >
    <div class="w-full max-w-md rounded-md border border-line bg-surface p-5 shadow-paper">
      <div class="flex items-start justify-between gap-2">
        <div class="min-w-0">
          <h3 class="text-balance text-lead font-semibold text-ink">
            {{ t('invalidModel.modalTitle') }}
          </h3>
          <p class="mt-1 text-pretty text-caption text-muted">
            {{ t('invalidModel.modalDesc') }}
          </p>
        </div>
        <UiCloseButton @press="emit('close')" />
      </div>

      <div class="mt-4 flex flex-col gap-3">
        <label class="flex flex-col gap-1">
          <span class="text-caption font-medium text-muted">{{ t('invalidModel.targetAgent') }}</span>
          <select
            v-model="targetAgent"
            :class="`w-full rounded-md border border-line bg-paper px-3 py-2 text-control text-ink ${INK_FOCUS_CLASSES}`"
          >
            <option v-for="agent in roster.agents" :key="agent.id" :value="agent.id">
              {{ agent.name }} ({{ agent.id }})
            </option>
          </select>
        </label>

        <label class="flex flex-col gap-1">
          <span class="text-caption font-medium text-muted">
            {{ t('invalidModel.modelLabel') }} {{ loadingModels ? `(${t('invalidModel.loadingProviders')})` : '' }}
          </span>
          <select
            v-model="selectedModel"
            :class="`w-full rounded-md border border-line bg-paper px-3 py-2 text-control text-ink ${INK_FOCUS_CLASSES}`"
          >
            <option value="" disabled>
              {{ t('invalidModel.selectPlaceholder') }}
            </option>
            <option v-for="m in modelChoices" :key="m.value" :value="m.value">
              {{ m.label }}
            </option>
          </select>
        </label>
      </div>

      <p v-if="saveError" class="mt-2 text-caption text-danger">{{ saveError }}</p>

      <div class="mt-5 flex justify-end gap-2">
        <UiButton variant="quiet" size="sm" @press="emit('close')">
          {{ t('common.cancel') }}
        </UiButton>
        <UiButton
          variant="primary"
          size="sm"
          :disabled="!selectedModel || saving"
          @press="applyModel"
        >
          {{ saving ? '...' : t('invalidModel.applyAndContinue') }}
        </UiButton>
      </div>
    </div>
  </div>
</template>
