<script setup lang="ts">
import { computed, nextTick, ref, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import UiCreateButton from '../../ui/UiCreateButton.vue'
import { trapFocus } from '../backlog/dialogFocus'
import type { ModelTier, ReasoningEffort } from '../team/teamApi'
import { useUsage } from '../usage/useUsage'
import EffortSegments from './modelPicker/EffortSegments.vue'
import { modelKey } from './modelPicker/modelKey'
import ModelOptionRow from './modelPicker/ModelOptionRow.vue'
import ModelPickerFooter from './modelPicker/ModelPickerFooter.vue'
import ProviderActionableState from './modelPicker/ProviderActionableState.vue'
import ProviderRail from './modelPicker/ProviderRail.vue'
import { useModelHighlight } from './modelPicker/useModelHighlight'
import { usePickerCatalog } from './modelPicker/usePickerCatalog'
import { resolveModelSelectionPayload, type CollapsedModelItem } from './providerModelCatalog'
import { useProviders } from './useProviders'

export interface ModelSelectionPayload {
  cli: string
  model: string
  modelTier: null
  reasoningEffort: ReasoningEffort | null
}

const props = withDefaults(
  defineProps<{
    open: boolean
    title?: string
    selectedProviderId?: string | null
    selectedModel?: string | null
    selectedModelTier?: ModelTier | null
    selectedEffort?: ReasoningEffort | null
    allowedProviderIds?: readonly string[] | null
    showBackupShortcut?: boolean
    midTurnHint?: boolean
    busy?: boolean
  }>(),
  {
    title: undefined,
    selectedProviderId: null,
    selectedModel: null,
    selectedModelTier: null,
    selectedEffort: null,
    allowedProviderIds: null,
    showBackupShortcut: true,
    midTurnHint: false,
    busy: false,
  },
)

const emit = defineEmits<{
  close: []
  select: [payload: ModelSelectionPayload]
  openBackup: []
}>()

const { t } = useI18n()
const providers = useProviders()
const usage = useUsage()
const catalog = usePickerCatalog(() => props)
const highlight = useModelHighlight(catalog, () => props.selectedEffort)
const { search, sections } = catalog

const titleId = useId()
const dialog = ref<HTMLElement>()
const searchInput = ref<HTMLInputElement>()
const rechecking = ref<string | null>(null)
let previousFocus: HTMLElement | null = null

const resolvedTitle = computed(() => props.title ?? t('providers.picker.title'))

// Com a lista à vista o foco vai para a busca; na tela de ação do provedor, para o próprio diálogo.
function focusEntry(): void {
  if (!catalog.needsAction.value) searchInput.value?.focus()
  else dialog.value?.focus()
}

// Atualização em segundo plano: falha mantém o que já está na tela, sem interromper a escolha.
function refreshInBackground(): void {
  void providers.checkStatus().catch(() => undefined)
  void providers.discoverAllInstalled(false)
  void usage.refresh().catch(() => undefined)
}

async function onOpen(): Promise<void> {
  previousFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null
  search.value = ''
  // Sem a lista de provedores o catálogo usa os presets do elenco; a falha da carga não impede abrir.
  if (providers.providers.length === 0) await providers.load().catch(() => undefined)
  catalog.activeTab.value = catalog.initialTab()
  highlight.reset()
  await nextTick()
  focusEntry()
  refreshInBackground()
}

watch(
  () => props.open,
  (isOpen) => {
    if (isOpen) return void onOpen()
    search.value = ''
    previousFocus?.focus()
    previousFocus = null
  },
)

function selectProvider(providerId: string): void {
  catalog.activeTab.value = providerId
  search.value = ''
  highlight.sync()
  void nextTick(() => {
    if (!catalog.needsAction.value) searchInput.value?.focus()
  })
}

function close(): void {
  if (!props.busy) emit('close')
}

function confirm(item: CollapsedModelItem, explicitEffort?: ReasoningEffort): void {
  const provider = catalog.source.value
  if (!item.selectable || props.busy || !provider) return
  const effort = explicitEffort ?? highlight.effortFor(item)
  if (effort) highlight.setEffort(item, effort)
  emit('select', resolveModelSelectionPayload(provider, item, effort))
}

function onSearchKeydown(event: KeyboardEvent): void {
  if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
    event.preventDefault()
    highlight.move(event.key === 'ArrowDown' ? 1 : -1)
    return
  }
  const target = highlight.highlighted.value
  if (event.key === 'Enter' && target) {
    event.preventDefault()
    confirm(target)
  }
}

function leaveFor(action: () => void): void {
  emit('close')
  action()
}

async function recheck(): Promise<void> {
  const id = catalog.rail.value?.id
  if (!id || rechecking.value) return
  rechecking.value = id
  try {
    await providers.checkStatus(id)
    const updated = providers.providers.find((provider) => provider.id === id)
    if (updated?.installed && updated.discovery) await providers.discover(id).catch(() => undefined)
    await usage.refresh(id).catch(() => undefined)
  } finally {
    rechecking.value = null
  }
}

async function refreshAll(): Promise<void> {
  await Promise.allSettled([providers.checkStatus(), providers.discoverAllInstalled(true), usage.refresh()])
}
</script>

<template>
  <Teleport to="body">
    <div v-if="open" class="fixed inset-0 z-50 flex items-center justify-center bg-overlay p-4" @click.self="close()">
      <section
        ref="dialog"
        data-testid="model-selector-dialog"
        role="dialog"
        aria-modal="true"
        :aria-labelledby="titleId"
        tabindex="-1"
        class="flex h-[min(660px,86vh)] w-[820px] max-w-[94vw] flex-col overflow-hidden rounded-md border border-line bg-surface shadow-paper focus:outline-none"
        @keydown.esc.stop="close()"
        @keydown.tab="trapFocus($event, dialog)"
      >
        <header class="flex items-center justify-between gap-3 border-b border-line px-4 py-3">
          <div class="flex min-w-0 items-center gap-2.5">
            <h2 :id="titleId" class="truncate text-control font-bold text-ink">{{ resolvedTitle }}</h2>
            <span v-if="midTurnHint" data-testid="model-selector-next-turn-hint" class="hidden rounded-sm bg-surface-2 px-2 py-0.5 text-tiny text-muted sm:inline-flex">
              {{ t('providers.picker.nextTurnHint') }}
            </span>
          </div>
          <div class="flex shrink-0 items-center gap-2">
            <UiCreateButton data-testid="model-selector-connect-provider" @press="leaveFor(() => providers.openAddProvider())">
              {{ t('providers.picker.connectProvider') }}
            </UiCreateButton>
            <UiCloseButton data-testid="model-selector-close" @press="close()" />
          </div>
        </header>

        <div class="flex min-h-0 flex-1 overflow-hidden">
          <ProviderRail :items="catalog.railItems.value" :selected-id="catalog.rail.value?.id ?? null" @select="selectProvider" />

          <div class="flex min-w-0 flex-1 flex-col overflow-hidden">
            <ProviderActionableState
              v-if="catalog.needsAction.value && catalog.rail.value"
              :rail="catalog.rail.value"
              :rechecking="rechecking === catalog.rail.value.id"
              @setup="(id) => leaveFor(() => providers.openSetup(id))"
              @recheck="recheck"
            />
            <template v-else>
              <div class="border-b border-line px-3.5 py-2.5">
                <div class="relative flex items-center">
                  <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" class="pointer-events-none absolute left-3 text-muted" aria-hidden="true">
                    <circle cx="11" cy="11" r="8" />
                    <line x1="21" y1="21" x2="16.65" y2="16.65" />
                  </svg>
                  <input
                    ref="searchInput"
                    v-model="search"
                    type="search"
                    data-testid="model-selector-search"
                    :aria-label="t('providers.picker.searchPlaceholder')"
                    :placeholder="t('providers.picker.searchPlaceholder')"
                    autocomplete="off"
                    class="h-8.5 w-full rounded-md border border-line bg-surface-2 pr-3 pl-9 text-control text-ink placeholder:text-faint focus:border-accent focus:bg-surface focus:outline-none"
                    @keydown="onSearchKeydown"
                  />
                </div>
              </div>
              <div v-if="catalog.showsFreeUpgrade.value && catalog.rail.value" class="flex items-center justify-between gap-2 border-b border-line bg-surface-2/60 px-3.5 py-2 text-small">
                <span class="text-muted">{{ t('providers.picker.freeModeBanner') }}</span>
                <button type="button" class="shrink-0 cursor-pointer font-medium text-accent hover:underline" @click="leaveFor(() => providers.openSetup(catalog.rail.value!.id))">
                  {{ t('providers.connect') }}
                </button>
              </div>
              <div data-testid="model-selector-list" class="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto px-3 py-2.5">
                <p v-if="sections.length === 0" data-testid="model-selector-empty" class="py-8 text-center text-caption text-muted">{{ t('providers.picker.emptySearch') }}</p>
                <div v-for="section in sections" :key="section.id" :data-testid="`model-section-${section.id}`" class="flex flex-col gap-0.5">
                  <div v-if="section.label" class="flex items-center justify-between gap-2 px-2 py-1">
                    <span class="text-tiny font-semibold tracking-wide text-muted uppercase">{{ section.label }}</span>
                    <span v-if="section.isFreeSection" class="rounded-sm bg-ok-soft px-1.5 py-0.5 text-tiny font-semibold text-ok">{{ t('providers.free') }}</span>
                  </div>
                  <ModelOptionRow
                    v-for="item in section.models"
                    :key="modelKey(item)"
                    :item="item"
                    :in-free-section="section.isFreeSection"
                    :highlighted="modelKey(item) === highlight.highlightedKey.value"
                    :busy="busy"
                    :effort="highlight.effortFor(item)"
                    @hover="highlight.highlightedKey.value = modelKey(item)"
                    @confirm="(effort) => confirm(item, effort)"
                  />
                </div>
              </div>
              <!-- Com o teclado, o esforço do modelo destacado se escolhe aqui antes do Enter. -->
              <div
                v-if="highlight.highlighted.value && highlight.highlighted.value.supportedEfforts.length > 0"
                data-testid="model-effort-footer-bar"
                class="flex items-center justify-between gap-2 border-t border-line bg-surface-2/40 px-3.5 py-2"
              >
                <span class="truncate text-tiny text-muted">
                  {{ t('providers.picker.effortFor') }} <strong class="font-medium text-ink">{{ highlight.highlighted.value.displayName }}</strong>
                </span>
                <EffortSegments
                  :levels="highlight.highlighted.value.supportedEfforts"
                  :current="highlight.effortFor(highlight.highlighted.value)"
                  :disabled="busy"
                  wide
                  @pick="highlight.setEffort(highlight.highlighted.value, $event)"
                />
              </div>
            </template>
          </div>
        </div>

        <ModelPickerFooter
          :show-backup="showBackupShortcut"
          :refreshing="catalog.refreshing.value"
          @backup="emit('openBackup')"
          @manage="leaveFor(() => providers.openSetup())"
          @refresh="refreshAll"
        />
      </section>
    </div>
  </Teleport>
</template>
