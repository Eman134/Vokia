<script setup lang="ts">
import { computed, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { Check, Copy, SlidersHorizontal, Terminal } from 'lucide-vue-next'
import UiButton from '../../../ui/UiButton.vue'
import UiField from '../../../ui/UiField.vue'
import UiNotice from '../../../ui/UiNotice.vue'
import PtyTerminalPane from '../../terminal/PtyTerminalPane.vue'
import TestResultLine from './TestResultLine.vue'
import type { ProviderAddFlow } from './useProviderAddFlow'
import { useTerminalSetup } from './useTerminalSetup'

const props = defineProps<{ flow: ProviderAddFlow }>()
const emit = defineEmits<{ advanced: []; close: []; running: [running: boolean] }>()

const { t } = useI18n()
const { cliCommand } = props.flow
const { phase, prepared, session, status, start, receiveOutput } = useTerminalSetup(props.flow)
watch(phase, (now) => emit('running', now !== 'idle'))
const failedTest = computed(() => {
  const result = props.flow.testResult.value
  return result && !result.ok ? result : null
})
</script>

<template>
  <div class="flex flex-col gap-4">
    <template v-if="!session">
      <p class="text-pretty text-caption text-muted">{{ t('providers.setup.quickIntro') }}</p>
      <form class="flex flex-col gap-3 sm:flex-row sm:items-end" @submit.prevent="start">
        <UiField
          v-model="cliCommand"
          class="min-w-0 flex-1"
          mono
          :label="t('providers.setup.commandLabel')"
          :hint="t('providers.setup.commandHint')"
        />
        <UiButton
          data-testid="setup-configure-btn"
          variant="primary"
          size="lg"
          :disabled="!cliCommand.trim() || phase !== 'idle'"
          @press="start"
        >
          <Terminal class="size-3.5" />
          <span>{{ phase === 'idle' ? t('providers.setup.configure') : status }}</span>
        </UiButton>
      </form>
    </template>

    <template v-else>
      <div class="flex items-center justify-between gap-3">
        <p class="min-w-0 text-pretty text-caption text-muted" role="status" data-testid="setup-terminal-status">{{ status }}</p>
        <UiButton class="shrink-0" data-testid="setup-terminal-copy-prompt" variant="quiet" size="sm" @press="flow.copyPrompt(prepared?.prompt)">
          <Check v-if="flow.copiedPrompt.value" class="size-3 text-ok" />
          <Copy v-else class="size-3" />
          <span>{{ flow.copiedPrompt.value ? t('providers.setup.copied') : t('providers.setup.copyPrompt') }}</span>
        </UiButton>
      </div>
      <!-- Esc e Tab são teclas da CLI: não podem fechar o diálogo nem mover o foco. -->
      <div
        class="flex h-88 overflow-hidden rounded-md border border-term-line"
        data-testid="setup-terminal"
        @keydown.esc.stop
        @keydown.tab.stop
      >
        <PtyTerminalPane class="flex-1" :key="session.id" :session="session" focused :zoomed="false" external @output="receiveOutput" />
      </div>
      <div v-if="failedTest" class="flex flex-wrap items-center justify-between gap-2">
        <TestResultLine class="min-w-0 flex-1" :result="failedTest" ok-key="providers.testOk" />
        <UiButton variant="quiet" size="sm" :disabled="!flow.canTestAndSave.value" @press="flow.testAndSave()">
          {{ t('providers.setup.testAgain') }}
        </UiButton>
        <UiButton variant="quiet" size="sm" :disabled="flow.saving.value" @press="flow.saveWithoutTest()">
          {{ t('providers.setup.saveAnyway') }}
        </UiButton>
      </div>
    </template>

    <UiNotice v-if="flow.error.value" :text="flow.error.value" @close="flow.error.value = null" />

    <div class="flex flex-wrap items-center justify-between gap-2 border-t border-line pt-3">
      <button
        type="button"
        data-testid="setup-switch-advanced"
        class="inline-flex cursor-pointer items-center gap-1.5 rounded-sm px-2 py-1 text-caption font-medium text-muted transition-colors hover:bg-hover hover:text-ink"
        @click="emit('advanced')"
      >
        <SlidersHorizontal class="size-3.5" />
        <span>{{ t('providers.setup.advanced') }}</span>
      </button>
      <UiButton variant="quiet" size="lg" @press="emit('close')">{{ t('common.cancel') }}</UiButton>
    </div>
  </div>
</template>
