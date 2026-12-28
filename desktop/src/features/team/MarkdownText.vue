<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../shell/useNavigation'
import { useOpenTarget } from '../sidePanel/useOpenTarget'
import { openArtifactFile } from '../artifacts/artifactApi'
import { fileUrlOf } from '../artifacts/preview/artifactMedia'
import { useArtifacts } from '../artifacts/useArtifacts'
import type { Attachment } from '../attachments/attachmentBlock'
import { useProjects } from '../projects/useProjects'
import { composerDraftKey, useConversationDrafts } from './useConversationDrafts'
import { useFeed } from './useFeed'
import { useRoster } from './useRoster'
import { renderMarkdown } from './markdown'
import { containsRenderableHtml, resolveRelativePath } from './markdownHtml'
import { useMessageLookup } from './useMessageLookup'
import { useMarkdownMentions } from './useMarkdownMentions'
import { useRemovedArtifactMarks } from './useRemovedArtifactMarks'
import { useRequests } from './useRequests'
import { useBacklog } from '../backlog/useBacklog'

const MENTION_SELECTOR = '[data-mention]'
const TASK_MENTION_SELECTOR = '[data-task-mention]'
const ARTIFACT_MENTION_SELECTOR = '[data-artifact-id]'
const ARTIFACT_GROUP_MENTION_SELECTOR = '[data-artifact-group-id]'
const MESSAGE_REF_SELECTOR = '[data-message-ref]'
const COPY_CODE_SELECTOR = '[data-copy-code]'
const CHECK_INDEX_ATTRIBUTE = 'checkIndex'
const REMOVED_ATTRIBUTE = 'removed'
const PROSE_CLASSES =
  'min-w-0 max-w-full [overflow-wrap:anywhere] flex flex-col gap-2 text-control text-ink [&_a]:text-accent [&_a]:underline [&_a]:[overflow-wrap:anywhere] [&_blockquote]:border-l-2 [&_blockquote]:border-line [&_blockquote]:pl-3 [&_blockquote]:text-muted [&_code]:rounded-sm [&_code]:bg-surface-2 [&_code]:px-1 [&_code]:py-0.5 [&_code]:font-mono [&_code]:text-small [&_code]:[overflow-wrap:anywhere] [&_del]:text-muted [&_details]:min-w-0 [&_details]:max-w-full [&_details]:rounded-md [&_details]:border [&_details]:border-line [&_details]:bg-surface-2/40 [&_details]:p-3 [&_em]:italic [&_h1]:border-b [&_h1]:border-line [&_h1]:pb-1.5 [&_h1]:text-page [&_h1]:font-bold [&_h2]:mt-2 [&_h2]:border-b [&_h2]:border-line [&_h2]:pb-1 [&_h2]:text-card-title [&_h2]:font-semibold [&_h3]:mt-1 [&_h3]:text-lead [&_h3]:font-semibold [&_h4]:font-semibold [&_h5]:font-semibold [&_h6]:font-semibold [&_hr]:my-2 [&_hr]:border-line [&_kbd]:inline-flex [&_kbd]:items-center [&_kbd]:gap-1 [&_kbd]:rounded-sm [&_kbd]:border [&_kbd]:border-line [&_kbd]:bg-surface-2 [&_kbd]:px-1.5 [&_kbd]:py-0.5 [&_kbd]:font-mono [&_kbd]:text-small [&_ol]:list-decimal [&_ol]:pl-5 [&_pre]:max-w-full [&_pre]:overflow-x-auto [&_pre]:p-3 [&_pre_code]:bg-transparent [&_pre_code]:p-0 [&_pre_code]:whitespace-pre [&_pre_code]:[overflow-wrap:normal] [&_strong]:font-semibold [&_sub]:text-small [&_sub]:text-muted [&_summary]:cursor-pointer [&_summary]:font-medium [&_sup]:text-small [&_table]:block [&_table]:w-full [&_table]:max-w-full [&_table]:overflow-x-auto [&_table]:border-collapse [&_td]:border [&_td]:border-line [&_td]:px-3 [&_td]:py-1.5 [&_td]:align-top [&_th]:border [&_th]:border-line [&_th]:bg-surface-2 [&_th]:px-3 [&_th]:py-1.5 [&_th]:text-left [&_th]:font-semibold [&_ul]:list-disc [&_ul]:pl-5 [&_[data-code-block]]:min-w-0 [&_[data-code-block]]:max-w-full'

const props = defineProps<{
  text: string
  tasks?: boolean
  agentMentions?: boolean
  githubHtml?: boolean
  htmlToggle?: boolean
  basePath?: string
  projectId?: number | null
  attachments?: readonly Attachment[]
}>()
const emit = defineEmits<{ toggle: [index: number, done: boolean] }>()

const { t } = useI18n()
const htmlPreview = ref(false)
const hasHtmlToggle = computed(
  () => props.htmlToggle === true && !props.githubHtml && containsRenderableHtml(props.text),
)
const effectiveGithubHtml = computed(
  () => props.githubHtml === true || (hasHtmlToggle.value && htmlPreview.value),
)

const navigation = useNavigation()
const openTarget = useOpenTarget()
const projects = useProjects()
const artifacts = useArtifacts()
const mentions = useMarkdownMentions()
const findMessage = useMessageLookup()
const requests = useRequests()
const backlog = useBacklog()
const drafts = useConversationDrafts()
const feed = useFeed()
const roster = useRoster()

const FILE_ARTIFACT_KINDS = new Set(['file', 'arquivo'])
const resolvedProjectId = computed(() => props.projectId ?? projects.selected?.id ?? null)

async function openArtifactTarget(artifactId: string, event: MouseEvent): Promise<void> {
  const projectId = resolvedProjectId.value
  if (artifactId.startsWith('plano-')) {
    navigation.openPlanArtifact(artifactId.slice('plano-'.length), projectId)
    return
  }
  if (!projectId) return
  if (projectId === projects.selected?.id && artifacts.loadedProjectId !== projectId) {
    await artifacts.load(projectId)
  }
  const summary = artifacts.loadedProjectId === projectId ? artifacts.documents.find((doc) => doc.id === artifactId) : undefined
  const isFileArtifact = summary ? FILE_ARTIFACT_KINDS.has(summary.kind) : artifactId.startsWith('arquivo-')
  if (isFileArtifact) {
    try {
      await openArtifactFile(projectId, artifactId)
      return
    } catch {
      // Fallback para a aba de Artefatos caso o arquivo físico não possa ser aberto.
    }
  }
  openTarget.artifact(artifactId, event, projectId)
}

function insertMention(event: MouseEvent): void {
  const target = event.target instanceof Element ? event.target : null
  const copyButton = target?.closest<HTMLButtonElement>(COPY_CODE_SELECTOR)
  if (copyButton) {
    event.stopPropagation()
    const codeText = copyButton.closest('[data-code-block]')?.querySelector('pre code')?.textContent ?? ''
    if (codeText !== '') {
      void navigator.clipboard.writeText(codeText).then(() => {
        const original = copyButton.dataset.originalLabel ?? copyButton.textContent ?? ''
        copyButton.dataset.originalLabel = original
        copyButton.textContent = '✓'
        window.setTimeout(() => {
          copyButton.textContent = original
        }, 1500)
      })
    }
    return
  }
  const groupElement = target?.closest<HTMLElement>(ARTIFACT_GROUP_MENTION_SELECTOR)
  const groupId = groupElement?.dataset.artifactGroupId
  if (groupId) {
    navigation.openArtifactGroup(groupId, resolvedProjectId.value)
    return
  }
  const artifactElement = target?.closest<HTMLElement>(ARTIFACT_MENTION_SELECTOR)
  const artifactId = artifactElement?.dataset.artifactId
  if (artifactId) {
    if (artifactElement?.dataset[REMOVED_ATTRIBUTE] !== 'true') void openArtifactTarget(artifactId, event)
    return
  }
  const messageTime = target?.closest<HTMLElement>(MESSAGE_REF_SELECTOR)?.dataset.messageRef
  if (messageTime) {
    const message = findMessage(Number(messageTime))
    if (message) navigation.openMessage(message)
    return
  }
  const taskElement = target?.closest<HTMLElement>(TASK_MENTION_SELECTOR)
  const itemId = taskElement?.dataset.taskMention
  if (itemId) {
    backlog.open(itemId)
    return
  }
  const anchorLink = target?.closest<HTMLAnchorElement>('a[href^="#"]')
  if (anchorLink && root.value) {
    const id = anchorLink.getAttribute('href')?.slice(1)
    if (id) {
      event.preventDefault()
      const heading = root.value.querySelector<HTMLElement>(`#${CSS.escape(id)}`)
      heading?.scrollIntoView({ behavior: 'smooth', block: 'start' })
    }
    return
  }
  const element = target?.closest<HTMLElement>(MENTION_SELECTOR)
  const agent = element?.dataset.mention
  if (agent) {
    const label = roster.nameOf(agent) || agent
    const mentionText = `@${label}`
    const activeField = document.querySelector<HTMLTextAreaElement>('[data-testid="conversation-composer-field"]')
    if (activeField) {
      const key = composerDraftKey('conversation', projects.selected?.id, feed.screen)
      const current = drafts.getText(key)
      const sep = current.length > 0 && !/\s$/.test(current) ? ' ' : ''
      drafts.setText(key, `${current}${sep}${mentionText} `)
      activeField.focus()
    } else {
      requests.requestMention(agent)
    }
  }
}

function toggleTask(event: Event): void {
  const input = event.target
  if (!(input instanceof HTMLInputElement)) return
  const index = Number(input.dataset[CHECK_INDEX_ATTRIBUTE])
  if (Number.isInteger(index)) emit('toggle', index, input.checked)
}

// renderMarkdown escapa todo o texto antes de montar o HTML (ou aplica allowlist GFM quando githubHtml está ativo).
const html = computed(() =>
  renderMarkdown(props.text, props.agentMentions ? mentions.agents : [], {
    taskList: props.tasks,
    githubHtml: effectiveGithubHtml.value,
    resolveAsset: props.basePath
      ? (relativePath) => fileUrlOf(resolveRelativePath(props.basePath!, relativePath))
      : undefined,
    taskMentions: mentions.taskMentions,
    artifactMentions: mentions.artifactMentions,
    artifactGroupMentions: mentions.artifactGroupMentions,
    findMessage,
    attachments: props.attachments,
  }),
)
const root = ref<HTMLElement>()
useRemovedArtifactMarks(root, html, resolvedProjectId)
</script>

<template>
  <div v-if="hasHtmlToggle" class="flex min-w-0 max-w-full flex-col gap-1.5">
    <div
      class="inline-flex w-fit items-center gap-0.5 rounded-sm border border-line bg-surface-2 p-0.5 text-micro"
      role="group"
      :aria-label="t('team.markdown.htmlViewAria')"
      data-testid="markdown-html-toggle"
    >
      <button
        type="button"
        :aria-pressed="!htmlPreview"
        data-testid="markdown-html-raw"
        :class="[
          'cursor-pointer rounded-sm px-1.5 py-0.5 font-medium transition-colors',
          !htmlPreview ? 'bg-surface text-ink shadow-seg' : 'text-muted hover:text-ink',
        ]"
        @click="htmlPreview = false"
      >
        {{ t('team.markdown.htmlRaw') }}
      </button>
      <button
        type="button"
        :aria-pressed="htmlPreview"
        data-testid="markdown-html-preview"
        :class="[
          'cursor-pointer rounded-sm px-1.5 py-0.5 font-medium transition-colors',
          htmlPreview ? 'bg-surface text-ink shadow-seg' : 'text-muted hover:text-ink',
        ]"
        @click="htmlPreview = true"
      >
        {{ t('team.markdown.htmlPreview') }}
      </button>
    </div>
    <div
      ref="root"
      :class="PROSE_CLASSES"
      @click="insertMention"
      @change="toggleTask"
      v-html="html"
    />
  </div>
  <div
    v-else
    ref="root"
    :class="PROSE_CLASSES"
    @click="insertMention"
    @change="toggleTask"
    v-html="html"
  />
</template>
