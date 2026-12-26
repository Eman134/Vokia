<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { ArrowLeft, ArrowRight, Check, Copy, SlidersHorizontal, Terminal } from 'lucide-vue-next'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiButton from '../../../ui/UiButton.vue'
import UiCloseButton from '../../../ui/UiCloseButton.vue'
import UiCommandBlock from '../../../ui/UiCommandBlock.vue'
import UiField from '../../../ui/UiField.vue'
import UiNotice from '../../../ui/UiNotice.vue'
import { usePtyTerminals } from '../../terminal/usePtyTerminals'
import { MODEL_TIERS } from './providerConfigDraft'
import SetupDialogShell from './SetupDialogShell.vue'
import TestResultLine from './TestResultLine.vue'
import { useProviderAddFlow } from './useProviderAddFlow'

const TIER_LABELS = {
  basic: 'providers.tierBasic',
  intermediate: 'providers.tierIntermediate',
  advanced: 'providers.tierAdvanced',
} as const
const JSON_PLACEHOLDER =
  '{"id": "gemini", "label": "Gemini CLI", "protocol": "generic-cli", "defaultCommand": "gemini", ...}'
const HELP_FLAG = '--help'
const JSON_ROWS = 5

const props = defineProps<{ initial: string }>()
const emit = defineEmits<{ close: [] }>()

const { t } = useI18n()
const ptyTerminals = usePtyTerminals()
const flow = useProviderAddFlow(props.initial, () => emit('close'))
const { cliName, cliCommand, inspectConfirmed, jsonInput, draft } = flow

const mode = ref<'quick' | 'advanced'>('quick')
const step = ref<1 | 2 | 3>(1)
const miniTerminalOpen = ref(false)
const launchingTerminal = ref(false)
const terminalHint = ref<string | null>(null)

const trimmedCommand = computed(() => cliCommand.value.trim())

const quickPrompt = computed(() => {
  if (flow.setupPrompt.value.trim()) return flow.setupPrompt.value
  const cmd = trimmedCommand.value || 'claude'
  return `Configure a CLI "${cmd}" no Vokia.\n\n1. Inspecione \`${cmd} --help\` para identificar flags de prompt não-interativo, modelo e permissões.\n2. Retorne o JSON de configuração de provedor para o Vokia com id, label, protocol ("generic-cli"), defaultCommand ("${cmd}") e tiers (basic, intermediate, advanced).\n3. Valide se a CLI está autenticada e pronta para uso.`
})

const stepItems = [
  { num: 1 as const, label: 'Comando' },
  { num: 2 as const, label: 'JSON' },
  { num: 3 as const, label: 'Modelos & Teste' },
]

function close(): void {
  if (!flow.saving.value) emit('close')
}

async function openMiniTerminal(): Promise<void> {
  if (!trimmedCommand.value) return
  if (!cliName.value.trim()) cliName.value = trimmedCommand.value
  miniTerminalOpen.value = true
  terminalHint.value = null
  if (!flow.setupPrompt.value) {
    try {
      await flow.buildPrompt()
    } catch {
      // Usa o prompt padrão pré-preenchido mesmo se o backend não responder.
    }
  }
}

async function launchRealTerminal(): Promise<void> {
  const cmd = trimmedCommand.value || 'claude'
  launchingTerminal.value = true
  terminalHint.value = null
  try {
    await navigator.clipboard?.writeText(quickPrompt.value).catch(() => undefined)
    await ptyTerminals.spawn({
      providerId: cmd,
      title: `Configurar ${cmd}`,
    })
    terminalHint.value = 'Terminal aberto! O prompt de configuração foi copiado para a área de transferência.'
  } catch (e) {
    terminalHint.value = `Não foi possível abrir o terminal integrado (${String(e)}). Copie o comando abaixo.`
  } finally {
    launchingTerminal.value = false
  }
}

function enterAdvanced(): void {
  if (trimmedCommand.value && !cliName.value.trim()) {
    cliName.value = trimmedCommand.value
  }
  mode.value = 'advanced'
  step.value = 1
}
</script>

<template>
  <SetupDialogShell
    :title="t('providers.setup.addTitle')"
    size-classes="max-h-[88vh] w-148 overflow-y-auto"
    testid="provider-add-dialog"
    @close="close"
  >
    <template #actions>
      <UiCloseButton @press="close()" />
    </template>

    <!-- MODO RÁPIDO (Padrão) -->
    <template v-if="mode === 'quick'">
      <p class="text-caption text-muted">
        Digite o comando da CLI da LLM (ex.: <code class="rounded-sm bg-surface-2 px-1 font-mono text-ink">claude</code>,
        <code class="rounded-sm bg-surface-2 px-1 font-mono text-ink">codex</code>,
        <code class="rounded-sm bg-surface-2 px-1 font-mono text-ink">gemini</code>).
        Vamos abrir um mini terminal com o prompt pronto para configurar no Vokia.
      </p>

      <div class="flex flex-col gap-3 sm:flex-row sm:items-end">
        <div class="min-w-0 flex-1">
          <UiField
            v-model="cliCommand"
            label="Comando da LLM"
            hint="ex.: claude"
            @keydown.enter.prevent="openMiniTerminal"
          />
        </div>
        <UiButton
          data-testid="setup-open-mini-terminal-btn"
          variant="primary"
          size="lg"
          :disabled="!trimmedCommand"
          @press="openMiniTerminal"
        >
          <Terminal class="size-3.5" />
          <span>Configurar no mini terminal</span>
        </UiButton>
      </div>

      <!-- Mini terminal embutido com comando + prompt pré-preenchido -->
      <div
        v-if="miniTerminalOpen"
        class="flex flex-col overflow-hidden rounded-md border border-term-line bg-term-bg text-term-ink shadow-paper"
        data-testid="setup-mini-terminal"
      >
        <div class="flex items-center justify-between border-b border-term-line bg-term-surface px-3 py-1.5 text-tiny">
          <div class="flex items-center gap-1.5">
            <span class="size-2 rounded-full bg-term-danger" />
            <span class="size-2 rounded-full bg-term-warn" />
            <span class="size-2 rounded-full bg-term-ok" />
            <span class="ml-2 font-mono text-term-muted">{{ trimmedCommand }} — setup</span>
          </div>
          <button
            type="button"
            class="inline-flex cursor-pointer items-center gap-1 rounded-sm px-2 py-0.5 text-tiny text-term-muted transition-colors hover:bg-term-ink/10 hover:text-term-ink"
            @click="flow.copyPrompt()"
          >
            <Check v-if="flow.copiedPrompt.value" class="size-3 text-term-ok" />
            <Copy v-else class="size-3" />
            <span>{{ flow.copiedPrompt.value ? 'Copiado' : 'Copiar prompt' }}</span>
          </button>
        </div>

        <div class="flex flex-col gap-2 p-3 font-mono text-tiny leading-relaxed">
          <div class="text-term-ok">$ {{ trimmedCommand }}</div>
          <pre class="max-h-36 overflow-y-auto whitespace-pre-wrap break-words rounded-sm bg-term-surface p-2 text-term-ink/90">{{ quickPrompt }}</pre>
          <div class="flex flex-wrap items-center justify-between gap-2 pt-1">
            <UiButton
              variant="quiet"
              size="sm"
              class="border-term-line! bg-term-ink/10! text-term-ink! hover:bg-term-ink/20!"
              :disabled="launchingTerminal"
              @press="launchRealTerminal"
            >
              <Terminal class="size-3" />
              <span>{{ launchingTerminal ? 'Abrindo...' : 'Abrir no terminal integrado' }}</span>
            </UiButton>
            <button
              type="button"
              class="cursor-pointer text-tiny text-term-muted hover:text-term-ink hover:underline"
              @click="() => { mode = 'advanced'; step = 2 }"
            >
              Já tenho o JSON →
            </button>
          </div>
          <p v-if="terminalHint" class="font-sans text-tiny text-term-ok">{{ terminalHint }}</p>
        </div>
      </div>

      <UiNotice v-if="flow.error.value" :text="flow.error.value" @close="flow.error.value = null" />

      <div class="flex flex-wrap items-center justify-between gap-2 border-t border-line pt-3">
        <button
          type="button"
          data-testid="setup-switch-advanced"
          class="inline-flex cursor-pointer items-center gap-1.5 rounded-sm px-2 py-1 text-caption font-medium text-muted transition-colors hover:bg-hover hover:text-ink"
          @click="enterAdvanced"
        >
          <SlidersHorizontal class="size-3.5" />
          <span>Configuração avançada</span>
        </button>

        <UiButton variant="quiet" size="lg" @press="close()">{{ t('common.cancel') }}</UiButton>
      </div>
    </template>

    <!-- MODO AVANÇADO (Wizard em 3 etapas) -->
    <template v-else>
      <div class="flex items-center justify-between gap-2">
        <button
          type="button"
          class="inline-flex cursor-pointer items-center gap-1 text-caption text-muted hover:text-ink"
          @click="mode = 'quick'"
        >
          <ArrowLeft class="size-3.5" />
          <span>Voltar ao modo rápido</span>
        </button>

        <nav class="flex items-center gap-1" aria-label="Etapas de configuração">
          <button
            v-for="item in stepItems"
            :key="item.num"
            type="button"
            class="inline-flex cursor-pointer items-center gap-1.5 rounded-full px-2.5 py-1 text-tiny font-medium transition-colors"
            :class="
              step === item.num
                ? 'bg-accent text-accent-ink'
                : step > item.num
                  ? 'bg-ok/15 text-ok'
                  : 'bg-surface-2 text-muted hover:text-ink'
            "
            @click="step = item.num"
          >
            <Check v-if="step > item.num" class="size-3" />
            <span v-else>{{ item.num }}</span>
            <span>{{ item.label }}</span>
          </button>
        </nav>
      </div>

      <!-- Etapa 1: Comando e Inspeção -->
      <div v-if="step === 1" class="flex flex-col gap-3 rounded-md border border-line bg-surface-2/30 p-3.5">
        <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <UiField v-model="cliName" :label="t('providers.setup.providerName')" :hint="t('providers.setup.exampleGemini')" />
          <UiField v-model="cliCommand" :label="t('providers.setup.baseCommand')" :hint="t('providers.setup.exampleGemini')" />
        </div>

        <label class="flex items-center gap-2 text-caption text-ink">
          <input v-model="inspectConfirmed" type="checkbox" class="accent-accent" data-testid="setup-inspect-confirm" />
          <span>
            {{ t('providers.setup.confirmHelpPre') }}
            <code class="font-mono">{{ HELP_FLAG }}</code>
            {{ t('providers.setup.confirmHelpPost') }}
          </span>
        </label>

        <div class="flex flex-wrap items-center gap-2">
          <UiButton data-testid="setup-inspect-btn" variant="quiet" size="sm" :disabled="!flow.canInspect.value" @press="flow.inspect()">
            {{ flow.inspecting.value ? t('providers.setup.inspecting') : t('providers.setup.inspectCli') }}
          </UiButton>
          <UiButton data-testid="setup-build-prompt-btn" variant="quiet" size="sm" :disabled="flow.generatingPrompt.value || !flow.hasCli.value" @press="flow.buildPrompt()">
            {{ flow.generatingPrompt.value ? t('providers.setup.generating') : t('providers.setup.buildPrompt') }}
          </UiButton>
          <UiButton data-testid="setup-auto-btn" variant="approve" size="sm" :disabled="flow.autoConfiguring.value || !flow.hasCli.value" @press="flow.autoConfigure()">
            {{ flow.autoConfiguring.value ? t('providers.setup.configuring') : t('providers.setup.autoConfigure') }}
          </UiButton>
        </div>

        <div v-if="flow.inspectResult.value" class="flex flex-col gap-1.5 rounded-md border border-line bg-surface p-3" data-testid="setup-inspect-result">
          <span class="text-caption font-medium" :class="flow.inspectResult.value.found ? 'text-ok' : 'text-warn-text'">
            {{ flow.inspectResult.value.found ? t('providers.setup.foundExecutable', { path: flow.inspectResult.value.programPath ?? cliCommand }) : t('providers.setup.executableNotFound') }}
          </span>
          <UiCommandBlock v-if="flow.inspectResult.value.helpText" class="max-h-32 overflow-y-auto" :command="flow.inspectResult.value.helpText" />
        </div>

        <div v-if="flow.setupPrompt.value" class="flex flex-col gap-2">
          <div class="flex items-center justify-between">
            <span class="text-label font-medium text-muted">{{ t('providers.setup.autoConfigPromptLabel') }}</span>
            <UiButton data-testid="setup-copy-prompt-btn" variant="quiet" size="sm" @press="flow.copyPrompt()">
              {{ flow.copiedPrompt.value ? t('providers.setup.copied') : t('providers.setup.copyPrompt') }}
            </UiButton>
          </div>
          <UiCommandBlock class="max-h-36 overflow-y-auto" :command="flow.setupPrompt.value" />
        </div>
      </div>

      <!-- Etapa 2: JSON -->
      <div v-else-if="step === 2" class="flex flex-col gap-2.5 rounded-md border border-line bg-surface-2/30 p-3.5">
        <div class="flex items-center justify-between">
          <span class="text-caption font-medium text-ink">{{ t('providers.setup.pasteJsonLabel') }}</span>
          <UiButton data-testid="setup-apply-json" variant="approve" size="sm" @press="flow.applyJson()">
            {{ t('providers.setup.applyJson') }}
          </UiButton>
        </div>
        <textarea
          v-model="jsonInput"
          :rows="JSON_ROWS"
          :placeholder="JSON_PLACEHOLDER"
          data-testid="setup-json-input"
          class="w-full rounded-md border border-line bg-surface p-2.5 font-mono text-small text-ink placeholder:text-faint"
          :class="INK_FOCUS_CLASSES"
        />
        <span v-if="flow.jsonError.value" role="alert" class="text-small text-danger">{{ flow.jsonError.value }}</span>
        <p class="text-tiny text-muted">
          Depois de aplicar o JSON, avance para revisar o ID, comando e modelos antes de testar e salvar.
        </p>
      </div>

      <!-- Etapa 3: Revisão, Modelos e Teste -->
      <div v-else class="flex flex-col gap-3 rounded-md border border-line bg-surface-2/30 p-3.5">
        <div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
          <UiField v-model="draft.id" :label="t('providers.setup.fieldId')" />
          <UiField v-model="draft.label" :label="t('providers.setup.fieldName')" />
          <UiField v-model="draft.defaultCommand" :label="t('providers.setup.fieldCommand')" />
        </div>
        <div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
          <UiField v-for="tier in MODEL_TIERS" :key="tier" v-model="draft.tiers[tier]" :label="t(TIER_LABELS[tier])" />
        </div>
        <TestResultLine v-if="flow.testResult.value" :result="flow.testResult.value" ok-key="providers.testOk" />
      </div>

      <UiNotice v-if="flow.error.value" :text="flow.error.value" @close="flow.error.value = null" />

      <div class="flex flex-wrap items-center justify-between gap-2 border-t border-line pt-3">
        <UiButton v-if="step > 1" variant="quiet" size="lg" @press="step = (step - 1) as 1 | 2">
          <ArrowLeft class="size-3.5" />
          <span>Anterior</span>
        </UiButton>
        <UiButton v-else variant="quiet" size="lg" @press="close()">{{ t('common.cancel') }}</UiButton>

        <div class="flex flex-wrap items-center gap-2">
          <UiButton v-if="step < 3" variant="primary" size="lg" @press="step = (step + 1) as 2 | 3">
            <span>Próxima</span>
            <ArrowRight class="size-3.5" />
          </UiButton>
          <template v-else>
            <UiButton
              v-if="flow.testResult.value && !flow.testResult.value.ok"
              variant="quiet"
              size="lg"
              :disabled="flow.saving.value"
              @press="flow.saveWithoutTest()"
            >
              {{ t('providers.setup.saveAnyway') }}
            </UiButton>
            <UiButton
              data-testid="setup-test-save-btn"
              variant="primary"
              size="lg"
              :disabled="!flow.canTestAndSave.value"
              @press="flow.testAndSave()"
            >
              {{ flow.testing.value ? t('providers.testing') : flow.saving.value ? t('common.saving') : t('providers.setup.testAndSave') }}
            </UiButton>
          </template>
        </div>
      </div>
    </template>
  </SetupDialogShell>
</template>
