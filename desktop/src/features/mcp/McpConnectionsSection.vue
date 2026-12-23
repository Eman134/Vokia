<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiChip from '../../ui/UiChip.vue'
import UiDeleteButton from '../../ui/UiDeleteButton.vue'
import UiEmpty from '../../ui/UiEmpty.vue'
import UiNotice from '../../ui/UiNotice.vue'
import UiSegmented from '../../ui/UiSegmented.vue'
import UiSwitch from '../../ui/UiSwitch.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { useProjects } from '../projects/useProjects'
import McpConnectDialog from './McpConnectDialog.vue'
import McpIcon from './McpIcon.vue'
import type { McpCatalogEntry, McpCategory, McpConnectionView, McpProjectState } from './mcpApi'
import { useMcpConnections } from './useMcpConnections'

const CARD_CLASSES = 'flex min-w-0 flex-col gap-3 rounded-md border border-line bg-surface p-4'
const GRID_CLASSES = 'grid grid-cols-[repeat(auto-fit,minmax(min(280px,100%),1fr))] gap-3'
const SEARCH_CLASSES = `h-9 w-full sm:max-w-72 rounded-md border border-line bg-surface px-3 text-control text-ink placeholder:text-faint ${INK_FOCUS_CLASSES}`
const PILL_CLASSES = 'inline-flex h-6 shrink-0 items-center rounded-sm px-2 text-caption font-medium'
const PILL_OK_CLASSES = `${PILL_CLASSES} bg-ok-soft text-ok`
const PILL_PENDING_CLASSES = `${PILL_CLASSES} bg-warn-soft text-warn-text`
const PILL_MUTED_CLASSES = `${PILL_CLASSES} bg-surface-2 text-muted`
const ALL_CATEGORIES = 'all'
const INHERIT = 'inherit'
const CATEGORY_ORDER: readonly McpCategory[] = ['code', 'browser', 'docs', 'productivity', 'data', 'memory']

type CategoryFilter = McpCategory | typeof ALL_CATEGORIES
type ProjectChoice = McpProjectState | typeof INHERIT

const { t } = useI18n()
const store = useMcpConnections()
const projects = useProjects()

const query = ref('')
const category = ref<CategoryFilter>(ALL_CATEGORIES)
const dialog = ref<{ entry: McpCatalogEntry | null; existing: McpConnectionView | null } | null>(null)
const error = ref<string | null>(null)

const connectedIds = computed(() => new Set(store.view.servers.map((server) => server.catalogId).filter(Boolean)))
const visibleCatalog = computed(() => {
  const text = query.value.trim().toLowerCase()
  return store.catalog.filter(
    (entry) =>
      (category.value === ALL_CATEGORIES || entry.category === category.value) &&
      (text === '' || `${entry.name} ${t(`mcp.catalog.${entry.id}`)}`.toLowerCase().includes(text)),
  )
})
const categoryOptions = computed(() => [
  { id: ALL_CATEGORIES as CategoryFilter, label: t('mcp.category.all') },
  ...CATEGORY_ORDER.map((id) => ({ id: id as CategoryFilter, label: t(`mcp.category.${id}`) })),
])
const projectChoices = computed(() => [
  { label: t('mcp.project.inherit'), value: INHERIT as ProjectChoice },
  { label: t('mcp.project.on'), value: 'on' as ProjectChoice },
  { label: t('mcp.project.off'), value: 'off' as ProjectChoice },
])

onMounted(() => {
  if (!store.loaded) void store.load()
})

function entryOf(server: McpConnectionView): McpCatalogEntry | null {
  return store.catalog.find((entry) => entry.id === server.catalogId) ?? null
}

function projectChoice(server: McpConnectionView): ProjectChoice {
  const id = projects.selected?.id
  return (id !== undefined && store.view.projects[String(id)]?.[server.id]) || INHERIT
}

async function run(action: () => Promise<void>): Promise<void> {
  error.value = null
  try {
    await action()
  } catch (err) {
    error.value = t('mcp.actionError', { error: String(err) })
  }
}

function setProjectChoice(server: McpConnectionView, choice: ProjectChoice): void {
  const id = projects.selected?.id
  if (id === undefined) return
  void run(() => store.setProjectState(id, server.id, choice === INHERIT ? null : choice))
}

function setDefault(server: McpConnectionView, enabled: boolean): void {
  const { secretsSaved: _saved, ...connection } = server
  void run(() => store.save({ ...connection, defaultEnabled: enabled }, {}, server.consentedAt !== null))
}
</script>

<template>
  <div class="flex min-w-0 flex-col gap-5" data-testid="mcp-section">
    <UiNotice v-if="error || store.error" :text="(error ?? store.error)!" @close="error = null" />
    <p class="max-w-[64ch] text-caption text-muted">{{ t('mcp.intro') }}</p>

    <section class="flex flex-col gap-3" :aria-label="t('mcp.connected.title')">
      <div class="flex items-center justify-between gap-3">
        <h3 class="text-control font-semibold text-ink">{{ t('mcp.connected.title') }}</h3>
        <UiButton variant="primary" size="sm" data-testid="mcp-add-custom" @press="dialog = { entry: null, existing: null }">
          {{ t('mcp.custom') }}
        </UiButton>
      </div>
      <p class="rounded-md bg-warn-soft px-3 py-2 text-small text-warn-text">{{ t('mcp.tokenCostWarning') }}</p>
      <UiEmpty v-if="store.view.servers.length === 0" :title="t('mcp.connected.emptyTitle')" :text="t('mcp.connected.emptyText')" />
      <div v-else :class="GRID_CLASSES">
        <article
          v-for="server in store.view.servers"
          :key="server.id"
          :class="CARD_CLASSES"
          :data-testid="`mcp-connected-${server.id}`"
        >
          <div class="flex min-w-0 items-start gap-3">
            <McpIcon :catalog-id="server.catalogId" />
            <div class="min-w-0 flex-1">
              <div class="flex flex-wrap items-center gap-2">
                <span class="truncate text-control font-semibold text-ink">{{ server.name }}</span>
                <span :class="server.consentedAt !== null ? PILL_OK_CLASSES : PILL_PENDING_CLASSES">
                  {{ server.consentedAt !== null ? t('mcp.status.ready') : t('mcp.status.needsConsent') }}
                </span>
              </div>
              <p class="truncate font-mono text-small text-muted">{{ server.transport === 'http' ? server.url : server.command }}</p>
            </div>
            <UiSwitch
              :model-value="server.defaultEnabled"
              :label="t('mcp.defaultEnabled', { name: server.name })"
              @update:model-value="setDefault(server, $event)"
            />
          </div>
          <div class="flex flex-col gap-1.5">
            <span class="text-label font-medium text-muted">{{ t('mcp.project.label', { project: projects.selected?.name ?? '—' }) }}</span>
            <UiSegmented
              :model-value="projectChoice(server)"
              :options="projectChoices"
              :label="t('mcp.project.label', { project: projects.selected?.name ?? '—' })"
              :disabled="projects.selected === undefined"
              wrap
              @update:model-value="setProjectChoice(server, $event)"
            />
          </div>
          <div class="flex items-center justify-end gap-2">
            <UiButton variant="quiet" size="sm" :data-testid="`mcp-edit-${server.id}`" @press="dialog = { entry: entryOf(server), existing: server }">
              {{ t('common.edit') }}
            </UiButton>
            <UiDeleteButton
              :label="t('mcp.remove')"
              :confirm-message="t('mcp.removeConfirm', { name: server.name })"
              :confirm-label="t('mcp.remove')"
              :data-testid="`mcp-remove-${server.id}`"
              @press="run(() => store.remove(server.id))"
            />
          </div>
        </article>
      </div>
    </section>

    <section class="flex flex-col gap-3" :aria-label="t('mcp.catalogTitle')">
      <div class="flex flex-wrap items-center justify-between gap-3">
        <h3 class="text-control font-semibold text-ink">{{ t('mcp.catalogTitle') }}</h3>
        <input v-model="query" type="search" :class="SEARCH_CLASSES" :placeholder="t('mcp.search')" :aria-label="t('mcp.search')" data-testid="mcp-search" />
      </div>
      <div class="flex flex-wrap gap-1.5">
        <UiChip
          v-for="option in categoryOptions"
          :key="option.id"
          :label="option.label"
          :selected="category === option.id"
          @press="category = option.id"
        />
      </div>
      <UiEmpty v-if="visibleCatalog.length === 0" :title="t('mcp.noResults')" />
      <div v-else :class="GRID_CLASSES">
        <article
          v-for="entry in visibleCatalog"
          :key="entry.id"
          :class="CARD_CLASSES"
          :data-testid="`mcp-catalog-${entry.id}`"
        >
          <div class="flex items-start gap-3">
            <McpIcon :catalog-id="entry.id" />
            <div class="min-w-0 flex-1">
              <span class="text-control font-semibold text-ink">{{ entry.name }}</span>
              <p class="text-caption text-muted">{{ t(`mcp.catalog.${entry.id}`) }}</p>
            </div>
          </div>
          <p v-if="entry.oauthOnly" class="text-small text-muted">{{ t('mcp.oauthHint') }}</p>
          <div class="mt-auto flex items-center justify-between gap-2">
            <span class="min-w-0 truncate text-small text-faint">
              {{ t(`mcp.category.${entry.category}`) }} · {{ entry.transport === 'http' ? t('mcp.remote') : t('mcp.localProcess') }}
            </span>
            <span v-if="entry.oauthOnly" :class="PILL_MUTED_CLASSES">{{ t('mcp.oauthSoon') }}</span>
            <span v-else-if="connectedIds.has(entry.id)" :class="PILL_OK_CLASSES">{{ t('mcp.status.connected') }}</span>
            <UiButton
              v-else
              variant="primary"
              size="sm"
              :data-testid="`mcp-connect-${entry.id}`"
              @press="dialog = { entry, existing: null }"
            >
              {{ t('mcp.connect') }}
            </UiButton>
          </div>
        </article>
      </div>
    </section>

    <!-- Fora do modal de Configurações: Escape, Tab e recorte dele não alcançam este diálogo. -->
    <Teleport to="body">
      <McpConnectDialog v-if="dialog" :entry="dialog.entry" :existing="dialog.existing" @close="dialog = null" />
    </Teleport>
  </div>
</template>
