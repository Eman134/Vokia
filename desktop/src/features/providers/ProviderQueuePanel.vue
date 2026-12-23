<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiDeleteButton from '../../ui/UiDeleteButton.vue'
import UiEditButton from '../../ui/UiEditButton.vue'
import UiNotice from '../../ui/UiNotice.vue'
import UiSegmented from '../../ui/UiSegmented.vue'
import UiSkeleton from '../../ui/UiSkeleton.vue'
import UiSwitch from '../../ui/UiSwitch.vue'
import { HAND_SELECTED_CLASSES, INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import type { OverrideReason } from '../team/events'
import type { ModelTier } from '../team/teamApi'
import { useActiveLlm } from './useActiveLlm'
import { useProviders } from './useProviders'

const PANEL_CLASSES = 'flex flex-col gap-4 rounded-md border border-line bg-surface p-5'
const ROW_BASE_CLASSES = 'group flex items-center gap-3 rounded-md border-[1.5px] px-3 py-2.5 transition-colors'
const ROW_PRIMARY_CLASSES = HAND_SELECTED_CLASSES
const ROW_IDLE_CLASSES = 'border-transparent hover:bg-surface-2'
const ROW_DRAG_OVER_CLASSES = 'border-dashed border-ink-pen'
const ROW_DIMMED_CLASSES = 'opacity-50'
const ROW_DRAGGING_CLASSES = 'opacity-60'
const ACTIONS_CLASSES = 'flex items-center gap-0.5 opacity-0 transition-opacity group-hover:opacity-100 group-focus-within:opacity-100 motion-reduce:transition-none'
const MENU_CLASSES = 'absolute top-full left-0 z-20 mt-1.5 flex min-w-56 flex-col rounded-md border border-line bg-surface p-1 shadow-paper'
const MENU_ITEM_CLASSES = `flex cursor-pointer items-center justify-between gap-3 rounded-sm px-2.5 py-1.5 text-left text-control text-ink hover:bg-hover ${INK_FOCUS_CLASSES}`
const TIER_ORDER: readonly ModelTier[] = ['basic', 'intermediate', 'advanced']
const COOLDOWN_MINUTES = [1, 2, 5, 15] as const
const SECONDS_PER_MINUTE = 60
const QUEUE_ROW_ATTR = 'data-queue-index'

const { t } = useI18n()
const providersStore = useProviders()
const activeLlm = useActiveLlm()

const loading = ref(true)
const saving = ref(false)
const failure = ref<string | null>(null)
const dragFrom = ref<number | null>(null)
const dragOver = ref<number | null>(null)
const addOpen = ref(false)
const addButton = ref<InstanceType<typeof UiButton> | null>(null)
const addMenu = ref<HTMLElement | null>(null)

const REASON_LABELS = computed((): Record<OverrideReason, string> => ({
  'usage-limit': t('providers.reasonUsageLimit'),
  'model-unavailable': t('providers.reasonModelUnavailable'),
  'manual-temp': t('providers.reasonManualTemp'),
}))

const COOLDOWN_OPTIONS = computed(() =>
  COOLDOWN_MINUTES.map((minutes) => ({
    label: t('providers.queue.cooldownMinutes', { count: minutes }),
    value: String(minutes * SECONDS_PER_MINUTE),
  })),
)

// Sem principal salvo, o primeiro instalado ocupa a posição 1 até o usuário mexer na fila.
const enabledProviders = computed(() =>
  providersStore.providers.filter((provider) => provider.enabled !== false),
)

// Provedor desativado não entra na fila nem pode ser adicionado a ela.
const queue = computed<string[]>(() => {
  const enabledIds = new Set(enabledProviders.value.map((provider) => provider.id))
  const primary =
    activeLlm.active.cli || enabledProviders.value.find((provider) => provider.installed)?.id || ''
  const ordered = [primary, ...activeLlm.fallback.chain.map((item) => item.cli)].filter((cli) => enabledIds.has(cli))
  return [...new Set(ordered)]
})

const outsideQueue = computed(() =>
  enabledProviders.value.filter((provider) => !queue.value.includes(provider.id)),
)

const cooldown = computed({
  get: () => String(activeLlm.fallback.cooldownSecs),
  set: (value: string) => {
    void persist(() => activeLlm.saveFallback({ ...activeLlm.fallback, cooldownSecs: Number(value) }))
  },
})

const autoSwitch = computed({
  get: () => activeLlm.fallback.enabled,
  set: (enabled: boolean) => {
    void persist(() => activeLlm.saveFallback({ ...activeLlm.fallback, enabled }))
  },
})

onMounted(async () => {
  try {
    await Promise.all([
      providersStore.providers.length === 0 ? providersStore.load() : Promise.resolve(),
      activeLlm.loaded ? activeLlm.loadOverrides() : activeLlm.load(),
    ])
  } catch (error) {
    failure.value = t('providers.queue.loadError', { error: String(error) })
  } finally {
    loading.value = false
  }
})

function providerOf(cli: string) {
  return providersStore.providers.find((provider) => provider.id === cli)
}

function labelOf(cli: string): string {
  return providerOf(cli)?.label ?? cli
}

function tierModels(cli: string): string {
  const provider = providerOf(cli)
  if (!provider) return ''
  return TIER_ORDER.map((tier) => provider.tiers[tier]?.trim() || provider.defaultModel || '—').join(' · ')
}

async function persist(action: () => Promise<void>): Promise<void> {
  saving.value = true
  failure.value = null
  try {
    await action()
  } catch (error) {
    failure.value = t('providers.queue.saveError', { error: String(error) })
  } finally {
    saving.value = false
  }
}

function saveOrder(next: readonly string[]): Promise<void> {
  return persist(() => activeLlm.saveQueue(next))
}

function makePrimary(cli: string): void {
  void saveOrder([cli, ...queue.value.filter((item) => item !== cli)])
}

function move(from: number, to: number): void {
  if (from === to || to < 0 || to >= queue.value.length) return
  const next = [...queue.value]
  const [item] = next.splice(from, 1)
  next.splice(to, 0, item)
  void saveOrder(next)
}

function remove(index: number): void {
  void saveOrder(queue.value.filter((_, idx) => idx !== index))
}

// O drag-and-drop HTML5 não dispara no WebView2 porque o Tauri captura o arrasto para anexos; por isso pointer events.
function rowIndexAt(clientX: number, clientY: number): number | null {
  const row = document.elementFromPoint(clientX, clientY)?.closest<HTMLElement>(`[${QUEUE_ROW_ATTR}]`)
  const index = Number(row?.getAttribute(QUEUE_ROW_ATTR))
  return row && Number.isInteger(index) ? index : null
}

function onDragMove(event: PointerEvent): void {
  dragOver.value = rowIndexAt(event.clientX, event.clientY)
}

function stopDrag(): void {
  dragFrom.value = null
  dragOver.value = null
  document.body.style.userSelect = ''
  window.removeEventListener('pointermove', onDragMove)
  window.removeEventListener('pointerup', onDragEnd)
  window.removeEventListener('pointercancel', stopDrag)
}

function onDragEnd(event: PointerEvent): void {
  const from = dragFrom.value
  const to = rowIndexAt(event.clientX, event.clientY)
  stopDrag()
  if (from !== null && to !== null) move(from, to)
}

function startDrag(event: PointerEvent, index: number): void {
  if (event.button !== 0 || saving.value) return
  event.preventDefault()
  dragFrom.value = index
  dragOver.value = index
  document.body.style.userSelect = 'none'
  window.addEventListener('pointermove', onDragMove)
  window.addEventListener('pointerup', onDragEnd)
  window.addEventListener('pointercancel', stopDrag)
}

onUnmounted(stopDrag)

async function toggleAddMenu(): Promise<void> {
  addOpen.value = !addOpen.value
  if (!addOpen.value) return
  await nextTick()
  addMenu.value?.querySelector<HTMLElement>('button')?.focus()
}

function closeAddMenu(): void {
  if (!addOpen.value) return
  addOpen.value = false
  void nextTick(() => (addButton.value?.$el as HTMLElement | undefined)?.focus())
}

function onAddMenuEscape(event: KeyboardEvent): void {
  if (!addOpen.value) return
  event.stopPropagation()
  closeAddMenu()
}

function addToQueue(cli: string): void {
  closeAddMenu()
  void saveOrder([...queue.value, cli])
}
</script>

<template>
  <div v-if="loading" class="flex flex-col gap-4">
    <section :class="PANEL_CLASSES">
      <UiSkeleton type="heading, subtitle, list-item, list-item" />
    </section>
  </div>
  <div v-else class="flex flex-col gap-4">
    <UiNotice v-if="failure !== null" :text="failure" @close="failure = null" />

    <section data-testid="provider-queue" :aria-labelledby="'provider-queue-title'" :class="PANEL_CLASSES">
      <div>
        <h3 id="provider-queue-title" class="text-control font-semibold text-ink">{{ t('providers.queue.title') }}</h3>
        <p class="text-caption text-muted">{{ t('providers.queue.description') }}</p>
      </div>

      <ol v-if="queue.length > 0" class="flex flex-col gap-1">
        <template v-for="(cli, index) in queue" :key="cli">
          <li v-if="index === 1" class="flex items-center gap-2 pl-5 text-tiny text-muted" aria-hidden="true">
            <span class="h-3.5 w-px bg-line" />
            {{ autoSwitch ? t('providers.queue.connectorAuto') : t('providers.queue.connectorOff') }}
          </li>
          <li
            :[QUEUE_ROW_ATTR]="index"
            :data-testid="`provider-queue-row-${cli}`"
            :class="[
              ROW_BASE_CLASSES,
              index === 0 ? ROW_PRIMARY_CLASSES : ROW_IDLE_CLASSES,
              dragFrom !== null && dragOver === index && dragFrom !== index && ROW_DRAG_OVER_CLASSES,
              dragFrom === index && ROW_DRAGGING_CLASSES,
              index > 0 && !autoSwitch && ROW_DIMMED_CLASSES,
            ]"
          >
            <span
              class="cursor-grab touch-none px-1 text-tiny text-faint select-none hover:text-ink active:cursor-grabbing"
              :title="t('providers.queue.dragToReorder')"
              :data-testid="`provider-queue-grip-${cli}`"
              aria-hidden="true"
              @pointerdown="startDrag($event, index)"
            >⋮⋮</span>
            <span class="w-5 shrink-0 text-center font-mono text-small font-semibold text-muted">{{ index + 1 }}</span>
            <span
              class="size-2 shrink-0 rounded-full"
              :class="providerOf(cli)?.installed ? 'bg-ok' : 'bg-warn'"
              :title="providerOf(cli)?.installed ? t('providers.queue.connected') : t('providers.queue.notInstalled')"
            />
            <span class="flex min-w-0 flex-1 flex-col">
              <span class="flex items-center gap-2">
                <span class="truncate text-control font-semibold text-ink">{{ labelOf(cli) }}</span>
                <span v-if="index === 0" class="font-hand text-annotation leading-none text-ink-pen">{{ t('providers.queue.primaryTag') }}</span>
                <span v-if="!providerOf(cli)?.installed" class="text-tiny text-warn-text">{{ t('providers.queue.notInstalled') }}</span>
              </span>
              <span class="truncate font-mono text-small text-muted">{{ tierModels(cli) }}</span>
            </span>
            <span :class="ACTIONS_CLASSES">
              <UiButton
                v-if="index > 0"
                variant="quiet"
                size="sm"
                :disabled="saving"
                :data-testid="`provider-make-primary-${cli}`"
                @press="makePrimary(cli)"
              >
                {{ t('providers.queue.makePrimary') }}
              </UiButton>
              <UiButton variant="quiet" size="sm" :disabled="saving || index === 0" :aria-label="t('providers.queue.moveUp')" @press="move(index, index - 1)">↑</UiButton>
              <UiButton variant="quiet" size="sm" :disabled="saving || index === queue.length - 1" :aria-label="t('providers.queue.moveDown')" @press="move(index, index + 1)">↓</UiButton>
              <UiEditButton :label="t('providers.queue.edit', { label: labelOf(cli) })" @press="providersStore.openSetup(cli)" />
              <UiDeleteButton
                :label="t('providers.queue.remove')"
                :disabled="saving || queue.length === 1"
                :confirm-title="t('providers.queue.removeTitle')"
                :confirm-message="t('providers.queue.removeMessage', { label: labelOf(cli) })"
                :confirm-label="t('providers.queue.remove')"
                @press="remove(index)"
              />
            </span>
          </li>
        </template>
      </ol>
      <p v-else class="rounded-md border border-dashed border-line px-4 py-5 text-center text-caption text-muted">
        {{ t('providers.queue.empty') }}
      </p>

      <div class="flex flex-wrap items-center gap-2">
        <div v-if="outsideQueue.length > 0" class="relative" @keydown.esc="onAddMenuEscape">
          <UiButton
            ref="addButton"
            variant="quiet"
            size="sm"
            :disabled="saving"
            aria-haspopup="menu"
            :aria-expanded="addOpen"
            data-testid="provider-queue-add"
            @press="toggleAddMenu()"
          >
            {{ t('providers.queue.add') }}
          </UiButton>
          <div v-if="addOpen" class="fixed inset-0 z-10" aria-hidden="true" @mousedown="closeAddMenu()" />
          <div
            v-if="addOpen"
            ref="addMenu"
            role="menu"
            :aria-label="t('providers.queue.addMenuLabel')"
            :class="MENU_CLASSES"
          >
            <button
              v-for="provider in outsideQueue"
              :key="provider.id"
              type="button"
              role="menuitem"
              :class="MENU_ITEM_CLASSES"
              @click="addToQueue(provider.id)"
            >
              <span>{{ provider.label }}</span>
              <span class="text-tiny" :class="provider.installed ? 'text-muted' : 'text-warn-text'">
                {{ provider.installed ? t('providers.queue.connected') : t('providers.queue.notInstalled') }}
              </span>
            </button>
          </div>
        </div>
        <UiButton variant="quiet" size="sm" @press="providersStore.openSetup()">{{ t('providers.queue.manage') }}</UiButton>
      </div>
    </section>

    <section :aria-labelledby="'provider-auto-title'" :class="PANEL_CLASSES">
      <div class="flex items-center justify-between gap-3">
        <div class="min-w-0">
          <h3 id="provider-auto-title" class="text-control font-semibold text-ink">{{ t('providers.queue.autoTitle') }}</h3>
          <p class="text-caption text-muted">{{ t('providers.queue.autoHint') }}</p>
        </div>
        <UiSwitch v-model="autoSwitch" :label="t('providers.queue.autoTitle')" :disabled="saving" />
      </div>
      <div class="flex flex-wrap items-center justify-between gap-3" :class="!autoSwitch && 'opacity-50'">
        <span class="text-label text-ink">{{ t('providers.queue.cooldownLabel') }}</span>
        <UiSegmented v-model="cooldown" :options="COOLDOWN_OPTIONS" :label="t('providers.queue.cooldownLabel')" :disabled="saving || !autoSwitch" />
      </div>
    </section>

    <section :aria-label="t('providers.queue.overridesTitle')" :class="PANEL_CLASSES">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h3 class="text-control font-semibold text-ink">{{ t('providers.queue.overridesTitle') }}</h3>
          <p class="text-caption text-muted">{{ t('providers.queue.overridesDesc') }}</p>
        </div>
        <UiButton v-if="activeLlm.overrides.length > 0" variant="quiet" size="sm" @press="activeLlm.clearAllOverrides()">
          {{ t('providers.queue.restoreAll') }}
        </UiButton>
      </div>
      <ul v-if="activeLlm.overrides.length > 0" class="flex flex-col divide-y divide-line rounded-md border border-line">
        <li v-for="ov in activeLlm.overrides" :key="ov.agent" class="flex flex-wrap items-center justify-between gap-2 px-3 py-2.5 text-caption">
          <div class="flex flex-col gap-0.5">
            <div class="flex items-center gap-2">
              <span class="font-semibold text-ink">{{ ov.agent }}</span>
              <span class="rounded-sm bg-warn-soft px-1.5 py-0.5 text-tiny font-medium text-warn-text">{{ REASON_LABELS[ov.reason] }}</span>
            </div>
            <span class="text-small text-muted">{{ labelOf(ov.originalCli) }} ({{ ov.originalModel }}) → {{ labelOf(ov.cli) }} ({{ ov.model }})</span>
          </div>
          <UiButton variant="quiet" size="sm" @press="activeLlm.clearOverride(ov.agent)">{{ t('providers.restore') }}</UiButton>
        </li>
      </ul>
      <p v-else class="text-caption text-muted">{{ t('providers.queue.noOverrides') }}</p>
    </section>
  </div>
</template>
