<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../shell/useNavigation'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiButton from '../../ui/UiButton.vue'
import { fetchArtifactVersions, type ArtifactDocument } from '../artifacts/artifactApi'
import { useBacklog } from '../backlog/useBacklog'
import { useProjects } from '../projects/useProjects'
import type { Agent } from '../team/events'
import { composerDraftKey, useConversationDrafts } from '../team/useConversationDrafts'
import { useFeed } from '../team/useFeed'
import { useRoster } from '../team/useRoster'
import { deletePrototypeFrame, putPrototypeFrame, setPrototypeTokens } from './prototypeApi'
import type { HtmlElementSelection } from './prototypeHtmlBridge'
import PrototypeHtmlFrame from './PrototypeHtmlFrame.vue'
import PrototypeContextMenu, { type PrototypeMenuItem } from './PrototypeContextMenu.vue'
import PrototypeInlineEditBox from './PrototypeInlineEditBox.vue'
import { usePrototypeEditor, ZOOM_MAX, ZOOM_MIN, ZOOM_RESET, type DevicePreset, type PrototypePlacement } from './usePrototypeEditor'
import {
  defaultHtmlTemplate,
  parsePrototypeBody,
  type PrototypeDevice,
  type PrototypeFrame,
  type PrototypeTokens,
} from './prototypeTypes'

const props = defineProps<{ document: ArtifactDocument; placement: PrototypePlacement }>()

const emit = defineEmits<{ updated: [doc: ArtifactDocument] }>()

const { t } = useI18n()
const projects = useProjects()
const roster = useRoster()
const feed = useFeed()
const drafts = useConversationDrafts()
const backlog = useBacklog()
const navigation = useNavigation()
const editor = usePrototypeEditor()

const stageRef = ref<HTMLElement>()
const tool = computed(() => editor.tool)
const panX = ref(0)
const panY = ref(0)
const selectedFrameId = ref<string | null>(null)
const selectedLayerId = ref<string | null>(null)
const selectedTag = ref<string>('div')
const selectedHtmlContext = ref<HtmlElementSelection | null>(null)
const editBoxPos = ref<{ x: number; y: number } | null>(null)
const editing = ref(false)
const menu = ref<{ x: number; y: number } | null>(null)
const assignee = ref<Agent | null>(null)
const assigneePicked = ref(false)
const lastAuthor = ref<string | null>(null)
const status = ref<{ text: string; error: boolean } | null>(null)
let statusTimer: ReturnType<typeof setTimeout> | null = null

// O feed da conversa não aparece nesta tela: o retorno das ações fica aqui, no próprio canvas.
function showStatus(text: string, error = false): void {
  status.value = { text, error }
  if (statusTimer !== null) clearTimeout(statusTimer)
  statusTimer = setTimeout(() => (status.value = null), STATUS_VISIBLE_MS)
}
const localTokens = ref<PrototypeTokens>({ radius: 10, gap: 14, theme: 'light' })

// Code drawer state
const codeFrameId = ref<string | null>(null)
const codeDraftTitle = ref('')
const codeDraftHtml = ref('')
const savingCode = ref(false)

const proto = computed(() => parsePrototypeBody(props.document.body, props.document.title))
const zoomScale = computed(() => Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, editor.zoom)))
const codeFrame = computed(() => proto.value.frames.find((f) => f.id === codeFrameId.value) ?? null)

watch(
  () => proto.value.tokens,
  (tokens) => {
    localTokens.value = { ...tokens }
  },
  { immediate: true, deep: true },
)

const USER_AUTHOR = 'user'
const STATUS_VISIBLE_MS = 3500

function agentIdOf(author: string | null | undefined): Agent | null {
  if (!author || author === USER_AUTHOR) return null
  const wanted = author.toLowerCase()
  return roster.agents.find((a) => a.id.toLowerCase() === wanted || a.name.toLowerCase() === wanted)?.id ?? null
}

// Quem fez a última alteração; sem versões salvas, quem criou o protótipo.
const defaultAssignee = computed(() => agentIdOf(lastAuthor.value) ?? agentIdOf(props.document.author) ?? roster.agents[0]?.id ?? null)

async function loadLastAuthor(): Promise<void> {
  const projectId = projects.selected?.id
  if (!projectId) return
  try {
    const versions = await fetchArtifactVersions(projectId, props.document.id)
    lastAuthor.value = versions.find((version) => agentIdOf(version.author))?.author ?? null
  } catch {
    lastAuthor.value = null
  }
}

watch(
  defaultAssignee,
  (next) => {
    if (!assigneePicked.value) assignee.value = next
  },
  { immediate: true },
)
watch(() => [props.document.id, props.document.updatedAt], () => void loadLastAuthor(), { immediate: true })
watch(() => props.document.id, () => (assigneePicked.value = false))

function onAssigneePicked(next: Agent | null): void {
  assignee.value = next
  assigneePicked.value = true
}

const menuItems = computed<PrototypeMenuItem[]>(() => [
  { id: 'edit', label: t('prototype.menuEdit') },
  { id: 'copyHtml', label: t('prototype.copyHtml') },
  { id: 'createCard', label: t('prototype.createCard') },
])

function stagePoint(clientX: number, clientY: number): { x: number; y: number } | null {
  const stage = stageRef.value
  if (!stage) return null
  const stageRect = stage.getBoundingClientRect()
  return {
    x: Math.max(20, (clientX - stageRect.left) / zoomScale.value),
    y: Math.max(20, (clientY - stageRect.top) / zoomScale.value),
  }
}

function openMenu(clientX: number, clientY: number): void {
  menu.value = { x: clientX, y: clientY }
  editing.value = false
}

function onSelectHtmlElement(payload: { selection: HtmlElementSelection; iframeRect: DOMRect }): void {
  const { selection, iframeRect } = payload
  selectedHtmlContext.value = selection
  selectedFrameId.value = selection.frameId
  selectedLayerId.value = selection.selector || selection.tag
  selectedTag.value = selection.tag
  const zoom = zoomScale.value
  const bottom = iframeRect.top + (selection.rect.top + selection.rect.height) * zoom
  editBoxPos.value = stagePoint(iframeRect.left + selection.rect.left * zoom, bottom + 12 * zoom)
  openMenu(iframeRect.left + selection.pointer.x * zoom, iframeRect.top + selection.pointer.y * zoom)
}

function onViewportContextMenu(event: MouseEvent): void {
  event.preventDefault()
  selectedFrameId.value = null
  selectedHtmlContext.value = null
  selectedLayerId.value = 'canvas'
  selectedTag.value = 'canvas'
  editBoxPos.value = stagePoint(event.clientX, event.clientY)
  openMenu(event.clientX, event.clientY)
}

function onViewportClick(): void {
  if (editing.value) closeEditBox()
}

function closeEditBox(): void {
  selectedLayerId.value = null
  selectedFrameId.value = null
  selectedHtmlContext.value = null
  editBoxPos.value = null
  editing.value = false
  menu.value = null
}

function onMenuPick(id: string): void {
  menu.value = null
  if (id === 'edit') editing.value = true
  else if (id === 'copyHtml') void copyFrameHtml()
  else if (id === 'createCard') createBacklogCard()
  if (id !== 'edit') closeEditBox()
}

function onMenuClose(): void {
  menu.value = null
  if (!editing.value) closeEditBox()
}

function panBy(dx: number, dy: number): void {
  panX.value += dx
  panY.value += dy
}

function onViewportPointerDown(event: PointerEvent): void {
  if (event.button !== 0 && event.button !== 1) return
  if ((event.target as HTMLElement).closest('[data-no-pan]')) return
  event.preventDefault()
  let lastX = event.clientX
  let lastY = event.clientY
  const onMove = (e: PointerEvent) => {
    panBy(e.clientX - lastX, e.clientY - lastY)
    lastX = e.clientX
    lastY = e.clientY
  }
  const onUp = () => {
    window.removeEventListener('pointermove', onMove)
    window.removeEventListener('pointerup', onUp)
  }
  window.addEventListener('pointermove', onMove)
  window.addEventListener('pointerup', onUp)
}

function onViewportWheel(event: WheelEvent): void {
  if (!event.ctrlKey && !event.metaKey) return
  event.preventDefault()
  editor.zoomBy(event.deltaY < 0 ? 0.1 : -0.1)
}

function resetCamera(): void {
  panX.value = 0
  panY.value = 0
  editor.zoom = ZOOM_RESET
}

async function saveTokens(): Promise<void> {
  const projectId = projects.selected?.id
  const frameId = proto.value.frames[0]?.id
  if (!projectId || !frameId) return
  try {
    const updated = await setPrototypeTokens(
      projectId,
      props.document.id,
      frameId,
      { ...localTokens.value },
      { author: 'user', label: 'Tokens' },
    )
    emit('updated', updated)
  } catch (error) {
    showStatus(error instanceof Error ? error.message : String(error), true)
  }
}

async function addFrame(preset: DevicePreset): Promise<void> {
  const projectId = projects.selected?.id
  if (!projectId) return
  const index = proto.value.frames.length + 1
  const frameId = `frame-${Date.now().toString(36)}`
  const title = `${preset.label} ${index}`
  try {
    const updated = await putPrototypeFrame(projectId, props.document.id, {
      frameId,
      title,
      width: preset.width,
      height: preset.height,
      device: preset.id,
      html: defaultHtmlTemplate(title),
    })
    emit('updated', updated)
  } catch (error) {
    showStatus(error instanceof Error ? error.message : String(error), true)
  }
}

async function resizeFrame(payload: { frameId: string; device: PrototypeDevice; width: number; height: number }): Promise<void> {
  const projectId = projects.selected?.id
  const frame = proto.value.frames.find((f) => f.id === payload.frameId)
  if (!projectId || !frame) return
  try {
    const updated = await putPrototypeFrame(projectId, props.document.id, {
      frameId: frame.id,
      title: frame.title,
      width: payload.width,
      height: payload.height,
      device: payload.device,
    })
    emit('updated', updated)
  } catch (error) {
    showStatus(error instanceof Error ? error.message : String(error), true)
  }
}

async function duplicateFrame(frameId: string): Promise<void> {
  const projectId = projects.selected?.id
  const frame = proto.value.frames.find((f) => f.id === frameId)
  if (!projectId || !frame) return
  const newId = `frame-${Date.now().toString(36)}`
  try {
    const updated = await putPrototypeFrame(projectId, props.document.id, {
      frameId: newId,
      title: `${frame.title} (copy)`,
      width: frame.width,
      height: frame.height,
      device: frame.device,
      html: frame.html ?? defaultHtmlTemplate(`${frame.title} (copy)`),
    })
    emit('updated', updated)
  } catch (error) {
    showStatus(error instanceof Error ? error.message : String(error), true)
  }
}

async function removeFrame(frameId: string): Promise<void> {
  const projectId = projects.selected?.id
  if (!projectId || proto.value.frames.length <= 1) return
  if (codeFrameId.value === frameId) codeFrameId.value = null
  try {
    const updated = await deletePrototypeFrame(projectId, props.document.id, frameId)
    emit('updated', updated)
  } catch (error) {
    showStatus(error instanceof Error ? error.message : String(error), true)
  }
}

function toggleCodeDrawer(frameId: string): void {
  if (codeFrameId.value === frameId) {
    codeFrameId.value = null
    return
  }
  const frame = proto.value.frames.find((f) => f.id === frameId)
  if (!frame) return
  codeFrameId.value = frame.id
  codeDraftTitle.value = frame.title
  codeDraftHtml.value = frame.html ?? defaultHtmlTemplate(frame.title)
}

async function saveCodeDrawer(): Promise<void> {
  const projectId = projects.selected?.id
  const frame = codeFrame.value
  if (!projectId || !frame || savingCode.value) return
  savingCode.value = true
  try {
    const updated = await putPrototypeFrame(projectId, props.document.id, {
      frameId: frame.id,
      title: codeDraftTitle.value.trim() || frame.title,
      width: frame.width,
      height: frame.height,
      device: frame.device,
      html: codeDraftHtml.value,
    })
    emit('updated', updated)
  } catch (error) {
    showStatus(error instanceof Error ? error.message : String(error), true)
  } finally {
    savingCode.value = false
  }
}

function onSubmitInlineEdit(prompt: string): void {
  const assigneeName = assignee.value ? roster.nameOf(assignee.value) : null
  if (!selectedLayerId.value || !assigneeName) return
  const htmlCtx = selectedHtmlContext.value
  const text =
    selectedFrameId.value && htmlCtx
      ? `@${assigneeName} no protótipo [${props.document.title}](artifact://${props.document.id}) (frame \`${selectedFrameId.value}\`, elemento \`${htmlCtx.selector}\` <${htmlCtx.tag}>${htmlCtx.text ? ` "${htmlCtx.text}"` : ''}): ${prompt}\n\nAtualize o HTML completo do frame usando \`prototype_put_frame\` (parâmetro \`html\`).`
      : `@${assigneeName} no protótipo [${props.document.title}](artifact://${props.document.id}): ${prompt}\n\nUse \`prototype_read_layers\` / \`prototype_find_layers\` para localizar o frame alvo e \`prototype_put_frame\` (parâmetro \`html\`) para criar ou atualizar o HTML.`
  const key = composerDraftKey('conversation', projects.selected?.id ?? null, feed.screen)
  drafts.setText(key, text)
  feed.notify(t('prototype.sentToAssignee', { agent: assigneeName, layer: selectedLayerId.value }))
  closeEditBox()
  navigation.goTo('conversas')
}

async function copyFrameHtml(frameId?: string): Promise<void> {
  const frame: PrototypeFrame | undefined =
    (frameId ? proto.value.frames.find((f) => f.id === frameId) : undefined) ??
    proto.value.frames.find((f) => f.id === selectedFrameId.value) ??
    proto.value.frames[0]
  if (!frame?.html) return
  try {
    await navigator.clipboard.writeText(frame.html)
    showStatus(t('prototype.copiedHtml', { title: frame.title }))
  } catch {
    showStatus(t('prototype.copyFailed'), true)
  }
}

function createBacklogCard(): void {
  const frame = proto.value.frames.find((f) => f.id === selectedFrameId.value) ?? proto.value.frames[0]
  const target = selectedLayerId.value ? `${frame?.title ?? ''} (${selectedLayerId.value})`.trim() : frame?.title ?? props.document.title
  const code = selectedHtmlContext.value?.outerHtml ?? frame?.html ?? ''
  backlog.startRequest({
    title: t('prototype.cardTitle', { target }),
    description: `[${props.document.title}](artifact://${props.document.id}) — ${target}${code ? `\n\n\`\`\`html\n${code.slice(0, 3000)}\n\`\`\`` : ''}`,
  })
}

const editorId = Symbol('prototype-canvas')
function attachEditor(): void {
  editor.attach(
    editorId,
    {
      addFrame: (preset) => void addFrame(preset),
      copyHtml: () => void copyFrameHtml(),
      createCard: createBacklogCard,
      resetCamera,
      closeEditBox,
    },
    { placement: props.placement, documentId: props.document.id },
  )
}
onMounted(attachEditor)
watch(() => props.document.id, attachEditor)
onBeforeUnmount(() => {
  editor.detach(editorId)
  if (statusTimer !== null) clearTimeout(statusTimer)
})
</script>

<template>
  <div class="relative flex h-full min-h-0 flex-1 overflow-hidden">
    <div
      data-testid="prototype-canvas-view"
      class="relative flex h-full min-h-0 flex-1 overflow-auto bg-paper select-none"
      :class="tool === 'pan' ? 'cursor-grab active:cursor-grabbing' : ''"
      @contextmenu="onViewportContextMenu"
      style="background-image: radial-gradient(var(--color-dot) 1.2px, transparent 1.2px); background-size: 20px 20px;"
      @click="onViewportClick"
      @pointerdown="onViewportPointerDown"
      @wheel="onViewportWheel"
    >
      <!-- Sliders de tokens -->
      <div
        v-if="editor.showSliders"
        data-testid="prototype-sliders-popover"
        data-no-pan
        class="absolute top-3 right-3 z-20 flex w-56 flex-col gap-2.5 rounded-md border border-line bg-surface p-3 shadow-bar"
        @click.stop
        @pointerdown.stop
      >
        <div class="flex items-center justify-between">
          <span class="text-caption font-semibold text-ink">{{ t('prototype.slidersTitle') }}</span>
          <button
            type="button"
            :aria-label="t('common.close')"
            :title="t('common.close')"
            class="grid size-6 cursor-pointer place-items-center rounded-sm text-muted hover:bg-hover hover:text-ink"
            :class="INK_FOCUS_CLASSES"
            @click="editor.showSliders = false"
          >
            ×
          </button>
        </div>
        <label class="flex flex-col gap-1 text-[11.5px] text-muted">
          <span class="flex justify-between"><span>{{ t('prototype.tokenRadius') }}</span><strong class="font-mono text-ink">{{ localTokens.radius }}px</strong></span>
          <input v-model.number="localTokens.radius" type="range" min="0" max="24" class="w-full cursor-pointer accent-accent" @change="saveTokens" />
        </label>
        <label class="flex flex-col gap-1 text-[11.5px] text-muted">
          <span class="flex justify-between"><span>{{ t('prototype.tokenGap') }}</span><strong class="font-mono text-ink">{{ localTokens.gap }}px</strong></span>
          <input v-model.number="localTokens.gap" type="range" min="6" max="26" class="w-full cursor-pointer accent-accent" @change="saveTokens" />
        </label>
        <div class="grid grid-cols-2 gap-1 rounded-md border border-line bg-surface-2 p-0.5">
          <button
            type="button"
            class="h-6 cursor-pointer rounded-sm text-tiny font-medium"
            :class="localTokens.theme === 'light' ? 'bg-surface font-semibold text-ink shadow-seg' : 'text-muted'"
            @click="localTokens.theme = 'light'; void saveTokens()"
          >
            {{ t('prototype.themeLight') }}
          </button>
          <button
            type="button"
            class="h-6 cursor-pointer rounded-sm text-tiny font-medium"
            :class="localTokens.theme === 'dark' ? 'bg-surface font-semibold text-ink shadow-seg' : 'text-muted'"
            @click="localTokens.theme = 'dark'; void saveTokens()"
          >
            {{ t('prototype.themeDark') }}
          </button>
        </div>
      </div>

      <!-- Palco infinito com múltiplos frames HTML -->
      <div
        ref="stageRef"
        class="relative flex min-w-max items-start gap-10 p-10 pb-36"
        :style="{ transform: `translate(${panX}px, ${panY}px) scale(${zoomScale})`, transformOrigin: '0 0' }"
      >
        <PrototypeHtmlFrame
          v-for="frame in proto.frames"
          :key="frame.id"
          :frame="frame"
          :tokens="localTokens"
          :pan-mode="tool === 'pan'"
          :highlighted="selectedFrameId === frame.id && selectedHtmlContext !== null"
          :code-open="codeFrameId === frame.id"
          :can-delete="proto.frames.length > 1"
          @select="onSelectHtmlElement"
          @pan="panBy($event.dx, $event.dy)"
          @resize="resizeFrame"
          @toggle-code="toggleCodeDrawer"
          @copy-html="copyFrameHtml"
          @duplicate="duplicateFrame"
          @delete="removeFrame"
        />

        <PrototypeInlineEditBox
          v-if="editing && selectedLayerId && editBoxPos"
          :assignee="assignee"
          :layer-id="selectedLayerId"
          :x="editBoxPos.x"
          :y="editBoxPos.y"
          data-no-pan
          @update:assignee="onAssigneePicked"
          @submit="onSubmitInlineEdit"
          @close="closeEditBox"
        />
      </div>
    </div>

    <div
      v-if="status"
      role="status"
      data-testid="prototype-status"
      class="pointer-events-none absolute bottom-4 left-4 z-30 max-w-md rounded-md border bg-surface px-3 py-2 text-caption shadow-paper"
      :class="status.error ? 'border-danger text-danger' : 'border-line text-ink'"
    >
      {{ status.text }}
    </div>

    <PrototypeContextMenu v-if="menu" :x="menu.x" :y="menu.y" :items="menuItems" @pick="onMenuPick" @close="onMenuClose" />

    <!-- Drawer lateral de edição HTML/CSS/JS ao vivo -->
    <aside
      v-if="codeFrame"
      class="flex w-96 shrink-0 flex-col border-l border-line bg-surface"
      data-testid="prototype-code-drawer"
    >
      <div class="flex items-center justify-between gap-2 border-b border-line px-3 py-2">
        <span class="text-caption font-semibold text-ink">{{ t('prototype.codeDrawerTitle') }}</span>
        <div class="flex items-center gap-1.5">
          <UiButton variant="primary" size="sm" :disabled="savingCode" data-testid="prototype-save-code" @press="saveCodeDrawer">
            {{ t('prototype.saveCode') }}
          </UiButton>
          <button
            type="button"
            class="grid size-6 cursor-pointer place-items-center rounded-sm text-muted hover:bg-hover hover:text-ink"
            :aria-label="t('common.close')"
            @click="codeFrameId = null"
          >
            ×
          </button>
        </div>
      </div>
      <div class="border-b border-line px-3 py-2">
        <label class="flex flex-col gap-1 text-tiny text-muted">
          <span>{{ t('prototype.frameTitleLabel') }}</span>
          <input
            v-model="codeDraftTitle"
            type="text"
            class="rounded-sm border border-line bg-surface-2 px-2 py-1 text-caption text-ink outline-none focus:border-accent"
          />
        </label>
      </div>
      <textarea
        v-model="codeDraftHtml"
        spellcheck="false"
        class="min-h-0 flex-1 resize-none bg-surface-2 p-3 font-mono text-[12px] leading-relaxed text-ink outline-none"
      />
    </aside>
  </div>
</template>
