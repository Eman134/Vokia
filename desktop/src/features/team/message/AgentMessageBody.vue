<script setup lang="ts">
import { computed, ref, toRef } from 'vue'
import { useI18n } from 'vue-i18n'
import ActivityRow from '../ActivityRow.vue'
import type { VokiaMessage } from '../events'
import InlineDecisionCard from '../InlineDecisionCard.vue'
import MarkdownText from '../MarkdownText.vue'
import { useRoster } from '../useRoster'
import CallRecapCard from './CallRecapCard.vue'
import EntityMessageCard from './EntityMessageCard.vue'
import AttachmentPreviewList from '../../attachments/AttachmentPreviewList.vue'
import ConnectorMessageCard from '../../mcp/ConnectorMessageCard.vue'
import UiButton from '../../../ui/UiButton.vue'
import { ROW_LIST_CLASSES } from './messageStyle'
import { useAgentContent } from './useAgentContent'
import { useChannelInvites } from './useChannelInvites'

const props = defineProps<{ message: VokiaMessage }>()

// Só os blocos de texto ficam na largura de leitura; código, diff e tabela usam a coluna inteira.
const READING_WIDTH_CLASSES =
  '[&>blockquote]:max-w-[80ch] [&>h3]:max-w-[80ch] [&>h4]:max-w-[80ch] [&>ol]:max-w-[80ch] [&>p]:max-w-[80ch] [&>ul]:max-w-[80ch]'

const COLLAPSE_CONFIRMATIONS_THRESHOLD = 4

const { t } = useI18n()
const roster = useRoster()
const message = toRef(props, 'message')
const content = useAgentContent(message)
const recapScope = computed(() => ({
  agent: props.message.from,
  itemId: props.message.itemId,
  channelId: props.message.channelId,
}))
const invites = useChannelInvites(message, content.invites)
const confirmationsExpanded = ref(false)
const canCollapseConfirmations = computed(() => content.confirmationRows.value.length > COLLAPSE_CONFIRMATIONS_THRESHOLD)
</script>

<template>
  <div v-if="content.confirmationRows.value.length > 0" class="flex min-w-0 flex-col gap-1">
    <button
      v-if="canCollapseConfirmations"
      type="button"
      class="inline-flex w-fit cursor-pointer items-center gap-1.5 text-caption font-medium text-muted hover:text-ink"
      :aria-expanded="confirmationsExpanded"
      data-testid="vokia-confirmations-toggle"
      @click="confirmationsExpanded = !confirmationsExpanded"
    >
      <span>{{ t('activity.confirmations.summary', { count: content.confirmationRows.value.length }) }}</span>
      <span aria-hidden="true">{{ confirmationsExpanded ? '▾' : '▸' }}</span>
    </button>
    <ul
      v-if="!canCollapseConfirmations || confirmationsExpanded"
      :class="ROW_LIST_CLASSES"
      data-testid="vokia-confirmations"
    >
      <ActivityRow v-for="row in content.confirmationRows.value" :key="row.id" :row="row" />
    </ul>
  </div>
  <MarkdownText v-if="content.cleanText.value !== ''" :class="READING_WIDTH_CLASSES" :text="content.cleanText.value" agent-mentions html-toggle />
  <CallRecapCard v-if="content.callRecap.value" :recap="content.callRecap.value" :scope="recapScope" />
  <div
    v-if="content.entityCards.value.length > 0"
    class="mt-1.5 flex flex-wrap gap-1.5"
    data-testid="agent-entity-cards"
  >
    <EntityMessageCard v-for="card in content.entityCards.value" :key="`${card.type}:${card.id}`" :card="card" />
  </div>
  <ConnectorMessageCard v-for="connector in content.connectorCards.value" :key="connector.id" :card="connector" />
  <InlineDecisionCard
    v-for="(decision, index) in content.decisions.value"
    :key="index"
    :decision="decision"
    :agent="message.from"
    :item-id="message.itemId"
  />
  <div v-if="invites.pending.value.length > 0" class="flex flex-wrap items-center gap-1.5 pt-1" data-testid="channel-invite-actions">
    <template v-for="inviteId in invites.pending.value" :key="inviteId">
      <UiButton variant="primary" size="sm" @press="invites.accept(inviteId)">
        + {{ t('team.channelInvite.addAgent', { name: roster.nameOf(inviteId) }) }}
      </UiButton>
      <UiButton variant="quiet" size="sm" @press="invites.dismiss(inviteId)">
        {{ t('team.channelInvite.dismiss') }}
      </UiButton>
    </template>
  </div>
  <AttachmentPreviewList v-if="content.attachments.value.length > 0" :attachments="content.attachments.value" class="mt-1" />
  <AttachmentPreviewList
    v-if="content.visualPreviews.value.length > 0"
    :attachments="content.visualPreviews.value"
    compact
    require-preview
    class="mt-1"
    data-testid="agent-visual-previews"
  />
</template>
