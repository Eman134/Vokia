<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES, SELECTED_CHOICE_CLASSES } from '../../../ui/handDrawn'
import UiButton from '../../../ui/UiButton.vue'
import { isAwaitingUser } from './providerCardStatus'
import type { ProviderLogin } from './useProviderLogin'

const SECRET_INPUT_CLASSES = 'h-8 min-w-52 flex-1 rounded-md border border-line bg-surface px-2.5 text-caption text-ink'
const FLOW_CLASSES = 'cursor-pointer rounded-sm border px-2.5 py-1 text-small font-medium transition-colors'
const PHASE_TEXT: Record<string, string> = { error: 'text-danger', completed: 'text-ok' }

const props = defineProps<{ providerId: string; login: ProviderLogin }>()
const { t } = useI18n()
const login = props.login
</script>

<template>
  <div
    :data-testid="`connect-panel-${providerId}`"
    class="flex flex-col gap-3 rounded-md border border-line bg-surface-2 p-3"
    @keydown.esc.stop="login.expanded.value = false"
  >
    <div class="flex flex-wrap gap-1.5">
      <button
        v-for="flow in login.flows.value"
        :key="flow.id"
        type="button"
        :class="[FLOW_CLASSES, INK_FOCUS_CLASSES, login.activeFlow.value?.id === flow.id ? SELECTED_CHOICE_CLASSES : 'border-line bg-surface text-ink hover:bg-hover']"
        @click="login.selectedFlowId.value = flow.id"
      >
        {{ flow.label }}
      </button>
    </div>

    <template v-if="login.activeFlow.value">
      <p v-if="login.activeFlow.value.description" class="text-small text-muted">{{ login.activeFlow.value.description }}</p>
      <div v-if="login.activeFlow.value.kind === 'api-key'" class="flex flex-wrap items-center gap-2">
        <input
          v-model="login.apiKey.value"
          type="password"
          autocomplete="off"
          :placeholder="t('providers.card.pasteKeyPlaceholder', { target: login.activeFlow.value.envVar ?? t('providers.card.theKey') })"
          :class="[SECRET_INPUT_CLASSES, INK_FOCUS_CLASSES]"
        />
        <UiButton variant="primary" size="sm" :disabled="login.busy.value || !login.apiKey.value.trim()" @press="login.start(login.activeFlow.value)">
          {{ login.busy.value ? t('common.saving') : t('providers.card.saveKey') }}
        </UiButton>
      </div>
      <div v-else class="flex flex-wrap items-center gap-2">
        <UiButton variant="primary" size="sm" :disabled="login.busy.value" @press="login.start(login.activeFlow.value)">
          {{
            login.busy.value
              ? t('providers.card.starting')
              : login.activeFlow.value.kind === 'free-no-login'
                ? t('providers.card.activateFreeMode')
                : t('providers.card.startConnection')
          }}
        </UiButton>
        <UiButton v-if="isAwaitingUser(login.state.value)" variant="quiet" size="sm" @press="login.cancel">{{ t('common.cancel') }}</UiButton>
      </div>
    </template>

    <div v-if="login.state.value && login.state.value.phase !== 'cancelled'" class="flex flex-col gap-2 rounded-sm border border-line bg-surface p-2.5 text-small">
      <p :class="PHASE_TEXT[login.state.value.phase] ?? 'text-ink'">{{ login.state.value.message }}</p>
      <div v-if="login.state.value.url" class="flex flex-wrap items-center gap-2">
        <span class="text-muted">{{ t('providers.card.linkLabel') }}</span>
        <a :href="login.state.value.url" target="_blank" rel="noopener noreferrer" class="cursor-pointer font-mono text-accent underline">{{ login.state.value.url }}</a>
      </div>
      <div v-if="login.state.value.userCode" class="flex items-center gap-2">
        <span class="text-muted">{{ t('providers.card.shortCodeLabel') }}</span>
        <code class="rounded-sm bg-surface-2 px-2 py-0.5 font-mono text-control font-bold text-ink">{{ login.state.value.userCode }}</code>
      </div>
      <div v-if="login.state.value.phase === 'awaiting-paste-code'" class="flex flex-wrap items-center gap-2">
        <input
          v-model="login.pasteCode.value"
          type="password"
          autocomplete="off"
          :placeholder="t('providers.card.pasteAuthCode')"
          :class="[SECRET_INPUT_CLASSES, INK_FOCUS_CLASSES]"
        />
        <UiButton variant="primary" size="sm" :disabled="login.busy.value || !login.pasteCode.value.trim()" @press="login.submitCode">
          {{ t('providers.card.sendCode') }}
        </UiButton>
      </div>
    </div>

    <p v-if="login.error.value" class="text-small text-danger">{{ login.error.value }}</p>
  </div>
</template>
