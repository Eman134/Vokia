<script setup lang="ts">
import { computed, onMounted, ref, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiChip from '../../ui/UiChip.vue'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import UiCommandBlock from '../../ui/UiCommandBlock.vue'
import UiField from '../../ui/UiField.vue'
import UiNotice from '../../ui/UiNotice.vue'
import McpIcon from './McpIcon.vue'
import UiSegmented from '../../ui/UiSegmented.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { trapFocus } from '../backlog/dialogFocus'
import {
  importMcpJson,
  testMcpConnection,
  type McpCatalogEntry,
  type McpConnection,
  type McpConnectionView,
  type McpTestResult,
  type McpTransport,
} from './mcpApi'
import { useMcpConnections } from './useMcpConnections'

const props = defineProps<{
  entry: McpCatalogEntry | null
  existing: McpConnectionView | null
}>()
const emit = defineEmits<{ close: [] }>()

const TEXTAREA_CLASSES = `min-h-20 w-full rounded-md border border-line bg-surface px-3 py-2 font-mono text-caption text-ink placeholder:text-faint ${INK_FOCUS_CLASSES}`
const INPUT_CLASSES = `h-9 w-full min-w-0 rounded-md border border-line bg-surface px-3 text-control text-ink placeholder:text-faint ${INK_FOCUS_CLASSES}`
const LABEL_CLASSES = 'text-label font-medium text-muted'
const TOOLS_SHOWN = 8
const BEARER_SECRET_KEY = 'TOKEN'
const NPX_COMMANDS = ['npx', 'uvx']
const TABS = ['form', 'import'] as const

type Tab = (typeof TABS)[number]

const { t } = useI18n()
const store = useMcpConnections()
const titleId = useId()
const dialog = ref<HTMLElement>()
const previousFocus = document.activeElement as HTMLElement | null

const tab = ref<Tab>('form')
const name = ref(props.existing?.name ?? props.entry?.name ?? '')
const transport = ref<McpTransport>(props.existing?.transport ?? props.entry?.transport ?? 'stdio')
const url = ref(props.existing?.url ?? props.entry?.url ?? '')
const command = ref(props.existing?.command ?? props.entry?.command ?? '')
const argsText = ref((props.existing?.args ?? props.entry?.args ?? []).join('\n'))
const envText = ref(Object.entries(props.existing?.env ?? {}).map(([key, value]) => `${key}=${value}`).join('\n'))
const defaultEnabled = ref(props.existing?.defaultEnabled ?? true)
const extraArg = ref(props.entry && props.existing ? (props.existing.args[props.entry.args.length] ?? '') : '')
const secretRows = ref<{ key: string; value: string }[]>(
  (props.existing?.secretKeys ?? props.entry?.secrets.map((secret) => secret.key) ?? []).map((key) => ({ key, value: '' })),
)
const consent = ref(false)
const saving = ref(false)
const testing = ref(false)
const error = ref<string | null>(null)
const testResult = ref<McpTestResult | null>(null)
const quickInput = ref('')
const importText = ref('')
const imported = ref<{ connection: McpConnection; secrets: Record<string, string> }[]>([])

const editing = computed(() => props.existing !== null)
const catalogId = computed(() => props.existing?.catalogId ?? props.entry?.id ?? null)
const bearerKey = computed(() => {
  if (transport.value !== 'http') return null
  if (props.entry) return props.entry.secrets.find((secret) => secret.bearer)?.key ?? null
  return props.existing?.bearerKey ?? (secretRows.value.length > 0 ? secretRows.value[0].key : null)
})
const savedKeys = computed(() => new Set(props.existing?.secretsSaved ?? []))
const catalogExtraArgs = computed(() => (props.entry?.extraArg && extraArg.value.trim() ? [extraArg.value.trim()] : []))

const connection = computed((): McpConnection => {
  const args = props.entry
    ? [...props.entry.args, ...catalogExtraArgs.value]
    : argsText.value.split('\n').map((line) => line.trim()).filter(Boolean)
  const env = Object.fromEntries(
    envText.value
      .split('\n')
      .map((line) => line.trim())
      .filter((line) => line.includes('='))
      .map((line) => [line.slice(0, line.indexOf('=')).trim(), line.slice(line.indexOf('=') + 1)]),
  )
  const id = props.existing?.id ?? slugOf(name.value)
  return {
    id,
    name: name.value.trim(),
    catalogId: catalogId.value,
    transport: transport.value,
    url: transport.value === 'http' ? url.value.trim() : null,
    command: transport.value === 'stdio' ? command.value.trim() : null,
    args: transport.value === 'stdio' ? args : [],
    env,
    secretKeys: secretRows.value.map((row) => row.key.trim()).filter(Boolean),
    bearerKey: bearerKey.value,
    defaultEnabled: defaultEnabled.value,
    consentedAt: props.existing?.consentedAt ?? null,
  }
})
const secretValues = computed(() =>
  Object.fromEntries(secretRows.value.filter((row) => row.key.trim() && row.value.trim()).map((row) => [row.key.trim(), row.value])),
)
const commandLine = computed(() =>
  transport.value === 'http' ? url.value.trim() : [command.value.trim(), ...connection.value.args].join(' ').trim(),
)
const runsDownloadedCode = computed(() => transport.value === 'stdio' && NPX_COMMANDS.includes(command.value.trim()))
const missingRequired = computed(() => {
  if (props.entry?.extraArg?.required && extraArg.value.trim() === '' && !editing.value) return true
  return (props.entry?.secrets ?? []).some(
    (secret) => secret.required && !savedKeys.value.has(secret.key) && !secretValues.value[secret.key],
  )
})
const canSubmit = computed(() => consent.value && !saving.value && !missingRequired.value && connection.value.name !== '')

function slugOf(value: string): string {
  return value.toLowerCase().replace(/[^a-z0-9_]+/g, '-').replace(/^-+|-+$/g, '')
}

watch(transport, (next) => {
  if (props.entry || editing.value) return
  if (next === 'http') {
    secretRows.value = [{ key: BEARER_SECRET_KEY, value: '' }]
  } else if (secretRows.value.every((row) => row.key === BEARER_SECRET_KEY)) {
    secretRows.value = []
  }
})

function addSecretRow(): void {
  secretRows.value.push({ key: '', value: '' })
}

function removeSecretRow(index: number): void {
  secretRows.value.splice(index, 1)
}

async function runTest(): Promise<void> {
  testing.value = true
  error.value = null
  testResult.value = null
  try {
    testResult.value = await testMcpConnection(connection.value, secretValues.value)
  } catch (err) {
    error.value = t('mcp.dialog.testError', { error: String(err) })
  } finally {
    testing.value = false
  }
}

async function submit(): Promise<void> {
  saving.value = true
  error.value = null
  try {
    await store.save(connection.value, secretValues.value, consent.value)
    close()
  } catch (err) {
    error.value = t('mcp.dialog.saveError', { error: String(err) })
  } finally {
    saving.value = false
  }
}

async function readImport(): Promise<void> {
  error.value = null
  try {
    imported.value = await importMcpJson(importText.value)
  } catch (err) {
    imported.value = []
    error.value = t('mcp.dialog.importError', { error: String(err) })
  }
}

function splitCommandLine(raw: string): string[] {
  const tokens: string[] = []
  let current = ''
  let quote: '"' | "'" | null = null
  for (let i = 0; i < raw.length; i += 1) {
    const ch = raw[i]!
    if (quote) {
      if (ch === quote) {
        quote = null
      } else {
        current += ch
      }
      continue
    }
    if (ch === '"' || ch === "'") {
      quote = ch
      continue
    }
    if (/\s/.test(ch)) {
      if (current.length > 0) {
        tokens.push(current)
        current = ''
      }
      continue
    }
    current += ch
  }
  if (current.length > 0) tokens.push(current)
  return tokens
}

function inferNameFromPackage(token: string): string {
  const clean = token.replace(/^@[^/]+\//, '').replace(/^server-/, '').replace(/^mcp-/, '')
  return clean ? clean.charAt(0).toUpperCase() + clean.slice(1) : ''
}

function applyQuickFill(): void {
  const raw = quickInput.value.trim()
  if (!raw) return
  if (/^https?:\/\//i.test(raw)) {
    transport.value = 'http'
    url.value = raw
    if (name.value.trim() === '') {
      try {
        const host = new URL(raw).hostname.replace(/^www\./, '').split('.')[0] ?? ''
        if (host) name.value = host.charAt(0).toUpperCase() + host.slice(1)
      } catch {
        // ignore invalid URL
      }
    }
    return
  }
  const tokens = splitCommandLine(raw)
  if (tokens.length === 0) return
  transport.value = 'stdio'
  command.value = tokens[0]!
  const rest = tokens.slice(1)
  argsText.value = rest.join('\n')
  if (name.value.trim() === '') {
    const pkg = rest.find((t) => !t.startsWith('-')) ?? tokens[0]!
    name.value = inferNameFromPackage(pkg)
  }
}

function useDraft(draft: { connection: McpConnection; secrets: Record<string, string> }): void {
  const source = draft.connection
  name.value = source.name
  transport.value = source.transport
  url.value = source.url ?? ''
  command.value = source.command ?? ''
  argsText.value = source.args.join('\n')
  envText.value = Object.entries(source.env).map(([key, value]) => `${key}=${value}`).join('\n')
  secretRows.value = source.secretKeys.map((key) => ({ key, value: draft.secrets[key] ?? '' }))
  testResult.value = null
  tab.value = 'form'
}

function close(): void {
  emit('close')
  previousFocus?.focus()
}

onMounted(() => dialog.value?.focus())

const transportOptions = computed(() => [
  { label: t('mcp.dialog.transportStdio'), value: 'stdio' as McpTransport },
  { label: t('mcp.dialog.transportHttp'), value: 'http' as McpTransport },
])
const tabOptions = computed(() => TABS.map((value) => ({ label: t(`mcp.dialog.tab.${value}`), value })))
</script>

<template>
  <Teleport to="body">
  <div class="fixed inset-0 z-50 flex items-center justify-center bg-overlay p-4" @click.self="close">
    <section
      ref="dialog"
      role="dialog"
      aria-modal="true"
      :aria-labelledby="titleId"
      tabindex="-1"
      data-testid="mcp-connect-dialog"
      class="flex max-h-[88vh] w-145 max-w-full flex-col gap-4 overflow-y-auto rounded-md border border-line bg-surface p-5 shadow-paper"
      @keydown.esc.stop="close"
      @keydown.tab="trapFocus($event, dialog)"
    >
      <header class="flex items-start gap-3">
        <McpIcon :catalog-id="catalogId" />
        <div class="min-w-0 flex-1">
          <h2 :id="titleId" class="text-control font-bold text-ink">
            {{ editing ? t('mcp.dialog.editTitle', { name: connection.name }) : entry ? t('mcp.dialog.connectTitle', { name: entry.name }) : t('mcp.dialog.customTitle') }}
          </h2>
          <p class="text-caption text-muted">{{ t('mcp.dialog.subtitle') }}</p>
        </div>
        <UiCloseButton @press="close" />
      </header>

      <UiNotice v-if="error" :text="error" @close="error = null" />

      <UiSegmented v-if="!entry && !editing" v-model="tab" :options="tabOptions" :label="t('mcp.dialog.tabsLabel')" />

      <div v-if="tab === 'import'" class="flex flex-col gap-3">
        <label class="flex flex-col gap-1.5">
          <span :class="LABEL_CLASSES">{{ t('mcp.dialog.importLabel') }}</span>
          <textarea v-model="importText" :class="TEXTAREA_CLASSES" placeholder='{ "mcpServers": { … } }' data-testid="mcp-import-text" />
        </label>
        <div class="flex flex-wrap items-center gap-2">
          <UiButton variant="quiet" size="sm" :disabled="importText.trim() === ''" data-testid="mcp-import-read" @press="readImport">
            {{ t('mcp.dialog.importRead') }}
          </UiButton>
          <UiChip v-for="draft in imported" :key="draft.connection.id" :label="draft.connection.name" @press="useDraft(draft)" />
        </div>
      </div>

      <div v-else class="flex flex-col gap-3">
        <div v-if="!entry && !editing" class="flex flex-col gap-1.5 rounded-md border border-dashed border-line bg-surface-2/60 p-3">
          <span :class="LABEL_CLASSES">{{ t('mcp.dialog.quickFillLabel') }}</span>
          <div class="flex items-center gap-2">
            <input
              v-model="quickInput"
              type="text"
              :class="INPUT_CLASSES"
              :placeholder="t('mcp.dialog.quickFillPlaceholder')"
              data-testid="mcp-quick-fill"
              @keydown.enter.prevent="applyQuickFill"
            />
            <UiButton variant="quiet" size="sm" :disabled="quickInput.trim() === ''" @press="applyQuickFill">
              {{ t('mcp.dialog.quickFillApply') }}
            </UiButton>
          </div>
        </div>
        <UiField v-if="!entry" v-model="name" :label="t('mcp.dialog.name')" data-testid="mcp-name" />
        <UiSegmented
          v-if="!entry && !editing"
          v-model="transport"
          :options="transportOptions"
          :label="t('mcp.dialog.transport')"
        />

        <template v-if="!entry">
          <UiField v-if="transport === 'http'" v-model="url" :label="t('mcp.dialog.url')" data-testid="mcp-url" />
          <template v-else>
            <UiField v-model="command" :label="t('mcp.dialog.command')" data-testid="mcp-command" />
            <label class="flex flex-col gap-1.5">
              <span :class="LABEL_CLASSES">{{ t('mcp.dialog.args') }}</span>
              <textarea v-model="argsText" :class="TEXTAREA_CLASSES" data-testid="mcp-args" />
            </label>
            <label class="flex flex-col gap-1.5">
              <span :class="LABEL_CLASSES">{{ t('mcp.dialog.env') }}</span>
              <textarea v-model="envText" :class="TEXTAREA_CLASSES" placeholder="CHAVE=valor" />
            </label>
          </template>
        </template>

        <label v-if="entry?.extraArg" class="flex flex-col gap-1.5">
          <span :class="LABEL_CLASSES">{{ t(`mcp.extraArg.${entry.id}`) }}</span>
          <input v-model="extraArg" :class="INPUT_CLASSES" data-testid="mcp-extra-arg" />
        </label>

        <div v-if="secretRows.length > 0 || (!entry && transport === 'stdio')" class="flex flex-col gap-2">
          <span :class="LABEL_CLASSES">{{ t('mcp.dialog.secrets') }}</span>
          <div v-for="(row, index) in secretRows" :key="index" class="flex flex-wrap items-center gap-2">
            <input
              v-model="row.key"
              :readonly="Boolean(entry) || transport === 'http'"
              :class="[INPUT_CLASSES, 'w-full font-mono sm:w-52 sm:shrink-0']"
              :placeholder="t('mcp.dialog.secretName')"
              :aria-label="t('mcp.dialog.secretName')"
            />
            <input
              v-model="row.value"
              type="password"
              autocomplete="off"
              :class="INPUT_CLASSES"
              :placeholder="savedKeys.has(row.key) ? t('mcp.dialog.secretSaved') : t('mcp.dialog.secretValue')"
              :aria-label="t('mcp.dialog.secretValue')"
              :data-testid="`mcp-secret-${row.key}`"
            />
            <UiButton v-if="!entry" variant="quiet" size="sm" :aria-label="t('mcp.dialog.removeSecret')" @press="removeSecretRow(index)">×</UiButton>
          </div>
          <div v-if="!entry && transport === 'stdio'">
            <UiButton variant="quiet" size="sm" data-testid="mcp-add-secret" @press="addSecretRow">{{ t('mcp.dialog.addSecret') }}</UiButton>
          </div>
        </div>

        <div class="flex flex-col gap-2 rounded-md border border-line bg-surface-2 p-3">
          <span :class="LABEL_CLASSES">{{ transport === 'http' ? t('mcp.dialog.willConnect') : t('mcp.dialog.willRun') }}</span>
          <UiCommandBlock :command="commandLine" />
          <p v-if="runsDownloadedCode" class="text-small text-warn-text">{{ t('mcp.dialog.downloadedCode') }}</p>
          <p v-if="transport === 'http'" class="text-small text-muted">{{ t('mcp.dialog.sendsToThirdParty') }}</p>
        </div>

        <label class="flex items-center gap-2 text-caption text-ink">
          <input v-model="defaultEnabled" type="checkbox" class="size-4 cursor-pointer accent-ink" />
          {{ t('mcp.dialog.defaultEnabled') }}
        </label>

        <div v-if="testResult" class="flex flex-col gap-1 rounded-md border border-line bg-ok-soft p-3" data-testid="mcp-test-result">
          <p class="text-caption font-medium text-ok">
            {{ t('mcp.dialog.testOk', { count: testResult.toolCount, ms: testResult.elapsedMs }) }}
          </p>
          <p class="font-mono text-small text-muted">
            {{ testResult.tools.slice(0, TOOLS_SHOWN).join(', ') }}{{ testResult.tools.length > TOOLS_SHOWN ? '…' : '' }}
          </p>
          <p class="text-small text-warn-text">{{ t('mcp.tokenCostWarning') }}</p>
        </div>

        <label class="flex items-start gap-2 text-caption text-ink">
          <input v-model="consent" type="checkbox" class="mt-0.5 size-4 cursor-pointer accent-ink" data-testid="mcp-consent" />
          <span>{{ t('mcp.dialog.consent') }}</span>
        </label>
      </div>

      <footer class="flex flex-wrap items-center justify-end gap-2 border-t border-line pt-3">
        <UiButton variant="quiet" size="lg" @press="close">{{ t('common.cancel') }}</UiButton>
        <UiButton v-if="tab === 'form'" variant="quiet" size="lg" :disabled="testing || connection.name === ''" data-testid="mcp-test" @press="runTest">
          {{ testing ? t('mcp.dialog.testing') : t('mcp.dialog.test') }}
        </UiButton>
        <UiButton v-if="tab === 'form'" variant="primary" size="lg" :disabled="!canSubmit" data-testid="mcp-submit" @press="submit">
          {{ saving ? t('common.saving') : editing ? t('common.save') : t('mcp.dialog.connect') }}
        </UiButton>
      </footer>
    </section>
  </div>
  </Teleport>
</template>
