<script setup lang="ts">
import { useNavigation } from '../../shell/useNavigation'
import Conversation from '../team/Conversation.vue'
import ConvertRoomDialog from './ephemeral/ConvertRoomDialog.vue'
import EphemeralConversation from './ephemeral/EphemeralConversation.vue'
import RoomSettingsDialog from './ephemeral/RoomSettingsDialog.vue'
import { useThreadPrototypePanel } from './useThreadPrototypePanel'
import { useWorkHub } from './useWorkHub'

const navigation = useNavigation()
const workHub = useWorkHub()
useThreadPrototypePanel()
</script>

<template>
  <section class="flex h-full min-h-0 min-w-0 flex-1 flex-col overflow-hidden bg-paper">
    <div v-if="navigation.conversationOpen" class="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden bg-paper">
      <Conversation v-if="!workHub.switchingProject" />
    </div>
    <!-- Um só elemento para rascunho e conversa: o envio em curso sobrevive à criação dela. -->
    <EphemeralConversation v-else :room="workHub.selectedRoom ?? workHub.draftRoom" />

    <RoomSettingsDialog />
    <ConvertRoomDialog />
  </section>
</template>
