<script setup lang="ts">
import { computed, ref } from 'vue'
import { useNavigation } from '../../shell/useNavigation'
import { useOpenTarget } from '../sidePanel/useOpenTarget'
import { openArtifactFile } from '../artifacts/artifactApi'
import { useArtifacts } from '../artifacts/useArtifacts'
import { useProjects } from '../projects/useProjects'
import { composerDraftKey, useConversationDrafts } from './useConversationDrafts'
import { useFeed } from './useFeed'
import { useRoster } from './useRoster'
import { renderMarkdown } from './markdown'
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

const props = defineProps<{ text: string; tasks?: boolean; agentMentions?: boolean }>()
const emit = defineEmits<{ toggle: [index: number, done: boolean] }>()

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

async function openArtifactTarget(artifactId: string, event: MouseEvent): Promise<void> {
  if (artifactId.startsWith('plano-')) {
    navigation.openPlanArtifact(artifactId.slice('plano-'.length))
    return
  }
  const projectId = projects.selected?.id
  if (!projectId) return
  if (artifacts.loadedProjectId !== projectId) {
    await artifacts.load(projectId)
  }
  const summary = artifacts.documents.find((doc) => doc.id === artifactId)
  if (summary && FILE_ARTIFACT_KINDS.has(summary.kind)) {
    try {
      await openArtifactFile(projectId, artifactId)
      return
    } catch {
      // Fallback para a aba de Artefatos caso o arquivo físico não possa ser aberto.
    }
  }
  openTarget.artifact(artifactId, event)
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
    navigation.openArtifactGroup(groupId)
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

// renderMarkdown escapa todo o texto antes de montar o HTML, então v-html recebe só marcação nossa.
const html = computed(() =>
  renderMarkdown(props.text, props.agentMentions ? mentions.agents : [], {
    taskList: props.tasks,
    taskMentions: mentions.taskMentions,
    artifactMentions: mentions.artifactMentions,
    artifactGroupMentions: mentions.artifactGroupMentions,
    findMessage,
  }),
)
const root = ref<HTMLElement>()
useRemovedArtifactMarks(root, html)
</script>

<template>
  <div
    ref="root"
    class="wrap-break-word flex flex-col gap-2 text-control text-ink [&_a]:text-accent [&_a]:underline [&_blockquote]:border-l-2 [&_blockquote]:border-line [&_blockquote]:pl-3 [&_blockquote]:text-muted [&_code]:rounded-sm [&_code]:bg-surface-2 [&_code]:px-1 [&_code]:py-0.5 [&_code]:font-mono [&_code]:text-small [&_del]:text-muted [&_em]:italic [&_h3]:font-semibold [&_h4]:font-semibold [&_h5]:font-semibold [&_h6]:font-semibold [&_hr]:border-line [&_ol]:list-decimal [&_ol]:pl-5 [&_pre]:overflow-x-auto [&_pre]:p-3 [&_pre_code]:bg-transparent [&_pre_code]:p-0 [&_strong]:font-semibold [&_table]:w-full [&_table]:border-collapse [&_td]:border [&_td]:border-line [&_td]:px-3 [&_td]:py-1.5 [&_td]:align-top [&_th]:border [&_th]:border-line [&_th]:bg-surface-2 [&_th]:px-3 [&_th]:py-1.5 [&_th]:text-left [&_th]:font-semibold [&_ul]:list-disc [&_ul]:pl-5"
    @click="insertMention"
    @change="toggleTask"
    v-html="html"
  />
</template>
