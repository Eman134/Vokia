<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import { useNavigation } from '../../shell/useNavigation'
import { MCP_SECTION_TITLE } from '../settings/configuracoesSample'
import McpIcon from './McpIcon.vue'
import type { ConnectorCardPayload } from './connectorCardBlock'

const props = defineProps<{
  card: ConnectorCardPayload
}>()

const { t } = useI18n()
const navigation = useNavigation()

const statusLabel = computed(() => {
  if (props.card.testError) return t('mcp.card.testFailed')
  if (typeof props.card.toolCount === 'number') {
    return t('mcp.card.connectedTools', { count: props.card.toolCount }, props.card.toolCount)
  }
  return props.card.enabled ? t('mcp.card.configuredActive') : t('mcp.card.configured')
})

const statusClass = computed(() => {
  if (props.card.testError) return 'bg-warn-soft text-warn-text'
  return 'bg-ok-soft text-ok'
})

const transportLabel = computed(() =>
  props.card.transport === 'http' ? t('mcp.card.http') : t('mcp.card.stdio'),
)

function openConnectors(): void {
  navigation.openSettingsSection(MCP_SECTION_TITLE)
}
</script>

<template>
  <article
    class="mt-1.5 flex w-full max-w-lg flex-col gap-2.5 rounded-md border border-line bg-surface p-3.5 shadow-paper"
    data-testid="connector-message-card"
  >
    <div class="flex items-start gap-2.5">
      <McpIcon :catalog-id="card.id" />
      <div class="min-w-0 flex-1">
        <div class="flex flex-wrap items-center gap-1.5">
          <span class="truncate text-control font-semibold text-ink">{{ card.name }}</span>
          <span class="rounded-sm border border-line bg-surface-2 px-1.5 py-0.5 font-mono text-tiny text-muted">
            {{ transportLabel }}
          </span>
          <span class="rounded-sm px-1.5 py-0.5 text-tiny font-medium" :class="statusClass">
            {{ statusLabel }}
          </span>
        </div>
        <p v-if="card.target" class="mt-1 truncate font-mono text-tiny text-muted" :title="card.target">
          {{ card.target }}
        </p>
        <p v-if="card.testError" class="mt-1 text-tiny text-warn-text">
          {{ card.testError }}
        </p>
      </div>
    </div>
    <div class="flex items-center justify-between gap-2 border-t border-line/70 pt-2">
      <span class="text-tiny text-muted">{{ t('mcp.card.configuredByAgent') }}</span>
      <UiButton variant="quiet" size="sm" data-testid="connector-card-open-settings" @press="openConnectors">
        {{ t('mcp.card.openConnectors') }}
      </UiButton>
    </div>
  </article>
</template>
