<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiButton from '../../../ui/UiButton.vue'
import UiCloseButton from '../../../ui/UiCloseButton.vue'
import UiCommandBlock from '../../../ui/UiCommandBlock.vue'
import UiField from '../../../ui/UiField.vue'
import UiNotice from '../../../ui/UiNotice.vue'
import { MODEL_TIERS } from './providerConfigDraft'
import SetupDialogShell from './SetupDialogShell.vue'
import TestResultLine from './TestResultLine.vue'
import { useProviderAddFlow } from './useProviderAddFlow'

const TIER_LABELS = { basic: 'providers.tierBasic', intermediate: 'providers.tierIntermediate', advanced: 'providers.tierAdvanced' } as const
const JSON_PLACEHOLDER = '{"id": "gemini", "label": "Gemini CLI", "protocol": "generic-cli", "defaultCommand": "gemini", ...}'
const HELP_FLAG = '--help'
const JSON_ROWS = 3

const props = defineProps<{ initial: string }>()
const emit = defineEmits<{ close: [] }>()

const { t } = useI18n()
const flow = useProviderAddFlow(props.initial, () => emit('close'))
const { cliName, cliCommand, inspectConfirmed, jsonInput, draft } = flow

function close(): void {
  if (!flow.saving.value) emit('close')
}
</script>

<template>
  <SetupDialogShell :title="t('providers.setup.addTitle')" size-classes="max-h-[88vh] w-145 overflow-y-auto" testid="provider-add-dialog" @close="close">
    <template #actions><UiCloseButton @press="close()" /></template>

    <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
      <UiField v-model="cliName" :label="t('providers.setup.providerName')" :hint="t('providers.setup.exampleGemini')" />
      <UiField v-model="cliCommand" :label="t('providers.setup.baseCommand')" :hint="t('providers.setup.exampleGemini')" />
    </div>
    <label class="flex items-center gap-2 text-caption text-ink">
      <input v-model="inspectConfirmed" type="checkbox" class="accent-accent" data-testid="setup-inspect-confirm" />
      <span>{{ t('providers.setup.confirmHelpPre') }} <code class="font-mono">{{ HELP_FLAG }}</code> {{ t('providers.setup.confirmHelpPost') }}</span>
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

    <div v-if="flow.inspectResult.value" class="flex flex-col gap-1.5 rounded-md border border-line bg-surface-2 p-3" data-testid="setup-inspect-result">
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

    <label class="flex flex-col gap-1.5">
      <span class="flex items-center justify-between text-label font-medium text-muted">
        <span>{{ t('providers.setup.pasteJsonLabel') }}</span>
        <button type="button" class="cursor-pointer text-accent hover:underline" data-testid="setup-apply-json" @click="flow.applyJson()">{{ t('providers.setup.applyJson') }}</button>
      </span>
      <textarea
        v-model="jsonInput"
        :rows="JSON_ROWS"
        :placeholder="JSON_PLACEHOLDER"
        data-testid="setup-json-input"
        class="w-full rounded-md border border-line bg-surface p-2.5 font-mono text-small text-ink placeholder:text-faint"
        :class="INK_FOCUS_CLASSES"
      />
      <span v-if="flow.jsonError.value" role="alert" class="text-small text-danger">{{ flow.jsonError.value }}</span>
    </label>

    <div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
      <UiField v-model="draft.id" :label="t('providers.setup.fieldId')" />
      <UiField v-model="draft.label" :label="t('providers.setup.fieldName')" />
      <UiField v-model="draft.defaultCommand" :label="t('providers.setup.fieldCommand')" />
    </div>
    <div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
      <UiField v-for="tier in MODEL_TIERS" :key="tier" v-model="draft.tiers[tier]" :label="t(TIER_LABELS[tier])" />
    </div>
    <TestResultLine v-if="flow.testResult.value" :result="flow.testResult.value" ok-key="providers.testOk" />
    <UiNotice v-if="flow.error.value" :text="flow.error.value" @close="flow.error.value = null" />

    <div class="flex flex-wrap justify-end gap-2 border-t border-line pt-3">
      <UiButton variant="quiet" size="lg" @press="close()">{{ t('common.cancel') }}</UiButton>
      <UiButton v-if="flow.testResult.value && !flow.testResult.value.ok" variant="quiet" size="lg" :disabled="flow.saving.value" @press="flow.saveWithoutTest()">
        {{ t('providers.setup.saveAnyway') }}
      </UiButton>
      <UiButton data-testid="setup-test-save-btn" variant="primary" size="lg" :disabled="!flow.canTestAndSave.value" @press="flow.testAndSave()">
        {{ flow.testing.value ? t('providers.testing') : flow.saving.value ? t('common.saving') : t('providers.setup.testAndSave') }}
      </UiButton>
    </div>
  </SetupDialogShell>
</template>
