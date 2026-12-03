<script setup lang="ts">
import { computed } from 'vue'
import { storeToRefs } from 'pinia'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiChip from '../../ui/UiChip.vue'
import UiNotice from '../../ui/UiNotice.vue'
import AgentPicker from '../agents/AgentPicker.vue'
import { useNovoProjeto } from './useNovoProjeto'

const { t } = useI18n()
const wizard = useNovoProjeto()
const { busy, error, linkedRepo, originKind, firstRequest, firstRequestAgent } = storeToRefs(wizard)

const quickStarters = computed(() => [
  t('projects.wizard.step3Starter1'),
  t('projects.wizard.step3Starter2'),
])
const canSendInitial = computed(() => firstRequest.value.trim().length > 0)
</script>

<template>
  <div class="flex flex-col gap-5">
    <p v-if="originKind === 'folder' && linkedRepo" data-testid="linked-repo" class="text-caption text-muted">
      {{ t('projects.wizard.linkedRepo') }} · {{ linkedRepo }}
    </p>

    <div class="flex flex-col gap-1.5">
      <span class="text-label font-medium text-ink">{{ t('projects.wizard.step3AgentLabel') }}</span>
      <AgentPicker
        v-model="firstRequestAgent"
        class="w-fit"
        test-id="wizard-first-agent"
      />
    </div>

    <div class="flex flex-col gap-1.5">
      <label for="wizard-first-request" class="text-label font-medium text-ink">
        {{ t('projects.wizard.step3RequestLabel') }}
      </label>
      <textarea
        id="wizard-first-request"
        v-model="firstRequest"
        rows="4"
        :placeholder="t('projects.wizard.step3RequestPlaceholder')"
        class="w-full resize-y rounded-md border border-line bg-surface-2 px-3 py-2 text-body text-ink outline-none placeholder:text-muted focus:border-accent"
        data-testid="wizard-first-request"
      />
      <div class="flex flex-wrap items-center gap-1.5 pt-1">
        <span class="text-tiny text-muted">{{ t('projects.wizard.step3QuickPromptsLabel') }}:</span>
        <UiChip
          v-for="(starter, idx) in quickStarters"
          :key="idx"
          :label="starter"
          @press="firstRequest = starter"
        />
      </div>
    </div>

    <div v-if="error?.field === 'general'" data-testid="create-error">
      <UiNotice :text="error.message" @close="error = null" />
    </div>

    <div class="flex flex-wrap items-center justify-end gap-2">
      <UiButton variant="quiet" size="lg" data-testid="step-back" @press="wizard.back">
        {{ t('common.back') }}
      </UiButton>
      <UiButton variant="quiet" size="lg" :disabled="busy" data-testid="step-create" @press="wizard.create(false)">
        {{ t('projects.wizard.createWithoutRequest') }}
      </UiButton>
      <UiButton
        variant="primary"
        size="lg"
        :disabled="busy || !canSendInitial"
        data-testid="step-create-send"
        @press="wizard.create(true)"
      >
        {{ t('projects.wizard.createAndSend') }}
      </UiButton>
    </div>
  </div>
</template>
