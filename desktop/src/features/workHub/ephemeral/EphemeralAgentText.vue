<script setup lang="ts">
import { computed } from 'vue'
import { extractConnectorCards } from '../../mcp/connectorCardBlock'
import ConnectorMessageCard from '../../mcp/ConnectorMessageCard.vue'
import MarkdownText from '../../team/MarkdownText.vue'
import CallRecapCard from '../../team/message/CallRecapCard.vue'
import { extractCallRecap } from '../../team/message/callRecapBlock'

const props = defineProps<{ text: string; projectId?: number | null; scope: { agent: string; roomId: string } }>()

const recap = computed(() => extractCallRecap(props.text))
const connectors = computed(() => extractConnectorCards(recap.value.text))
</script>

<template>
  <MarkdownText v-if="connectors.text" :text="connectors.text" :project-id="projectId" agent-mentions html-toggle />
  <ConnectorMessageCard v-for="card in connectors.cards" :key="card.id" :card="card" />
  <CallRecapCard v-if="recap.recap" :recap="recap.recap" :scope="scope" />
</template>
