<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { ChevronDown, ChevronRight, FolderPlus, Pencil, Plus, Trash2 } from 'lucide-vue-next'
import ChannelDialog from '../../features/channels/ChannelDialog.vue'
import ChannelMenu from '../../features/channels/ChannelMenu.vue'
import { GENERAL_CHANNEL_NAME } from '../../features/channels/channelRouting'
import type { Channel } from '../../features/channels/channelsApi'
import { useChannels } from '../../features/channels/useChannels'
import { useFeed } from '../../features/team/useFeed'
import { DEFAULT_CATEGORY_ID, useChannelCategories } from '../../features/workHub/useChannelCategories'
import { useWorkHub } from '../../features/workHub/useWorkHub'
import UiIcon from '../../ui/UiIcon.vue'
import UiNotice from '../../ui/UiNotice.vue'
import InlineNameForm from './InlineNameForm.vue'
import MoveChannelMenu from './MoveChannelMenu.vue'
import SidebarChannelRow from './SidebarChannelRow.vue'
import { ICON_BUTTON_CLASSES, ROW_CLASSES } from './sidebarClasses'

interface ChannelGroup {
  id: string
  name: string
  channels: Channel[]
}

const HEADER_ACTION_CLASSES = `${ICON_BUTTON_CLASSES} size-5.5!`
const ARCHIVED_GROUP_ID = 'archived'

const props = defineProps<{ projectId: number }>()

const { t } = useI18n()
const channels = useChannels()
const categories = useChannelCategories()
const feed = useFeed()
const workHub = useWorkHub()

const closedGroups = ref<Record<string, boolean>>({ [ARCHIVED_GROUP_ID]: true })
const creating = ref(false)
const renamingId = ref<string | null>(null)
const moving = ref<{ channel: Channel; x: number; y: number } | null>(null)
const dialog = ref<{ channel?: Channel } | null>(null)
const failure = ref<string | null>(null)

const groups = computed<ChannelGroup[]>(() => {
  const custom = categories.categoriesOf(props.projectId)
  const placed = new Set(custom.flatMap((category) => category.channelIds))
  return [
    {
      id: DEFAULT_CATEGORY_ID,
      name: categories.defaultNameOf(props.projectId, t('sidebar.channels')),
      channels: channels.channels.filter((channel) => !placed.has(channel.id)),
    },
    ...custom.map((category) => ({
      id: category.id,
      name: category.name,
      channels: category.channelIds.map((id) => channels.findById(id)).filter((channel): channel is Channel => Boolean(channel) && channels.channels.includes(channel!)),
    })),
  ]
})

function toggleGroup(id: string): void {
  closedGroups.value = { ...closedGroups.value, [id]: !closedGroups.value[id] }
}

function createCategory(name: string): void {
  categories.create(props.projectId, name)
  creating.value = false
}

function renameCategory(id: string, name: string): void {
  categories.rename(props.projectId, id, name)
  renamingId.value = null
}

function openMoveMenu(channel: Channel, event: MouseEvent): void {
  if (groups.value.length > 1) moving.value = { channel, x: event.clientX, y: event.clientY }
}

function moveTo(categoryId: string): void {
  if (moving.value) categories.moveChannel(props.projectId, moving.value.channel.id, categoryId)
  moving.value = null
}

// O canal aberto que é arquivado ou removido deixaria a conversa sem destino: volta ao #geral.
async function changeChannel(channel: Channel, action: () => Promise<unknown>, leaves: boolean): Promise<void> {
  failure.value = null
  try {
    await action()
    const isOpen = feed.screen.kind === 'channel' && feed.screen.channel === channel.id
    if (leaves && isOpen) await workHub.openChannel(GENERAL_CHANNEL_NAME)
  } catch (error) {
    failure.value = String(error)
  }
}
</script>

<template>
  <div data-testid="sidebar-channels">
    <section v-for="(group, index) in groups" :key="group.id" :class="index > 0 && 'mt-2'">
      <InlineNameForm
        v-if="renamingId === group.id"
        :initial="group.name"
        :placeholder="t('sidebar.category.name')"
        :submit-label="t('sidebar.category.rename')"
        @submit="renameCategory(group.id, $event)"
        @cancel="renamingId = null"
      />
      <div v-else class="group/category relative flex items-center">
        <button type="button" :class="[ROW_CLASSES, 'pl-1.5 font-semibold text-ink hover:bg-hover']" :aria-expanded="!closedGroups[group.id]" @click="toggleGroup(group.id)">
          <UiIcon :icon="closedGroups[group.id] ? ChevronRight : ChevronDown" :size="12" class="shrink-0 text-muted" />
          <span class="min-w-0 flex-1 truncate">{{ group.name }}</span>
        </button>
        <div class="absolute right-1 flex items-center rounded-sm bg-paper opacity-0 transition-opacity group-hover/category:opacity-100 focus-within:opacity-100 motion-reduce:transition-none">
          <button type="button" :class="HEADER_ACTION_CLASSES" :title="t('sidebar.category.rename')" :aria-label="t('sidebar.category.rename')" @click="renamingId = group.id">
            <Pencil class="size-3" />
          </button>
          <template v-if="group.id === DEFAULT_CATEGORY_ID">
            <button type="button" data-testid="work-hub-new-category" :class="HEADER_ACTION_CLASSES" :title="t('sidebar.category.create')" :aria-label="t('sidebar.category.create')" @click="creating = true">
              <FolderPlus class="size-3.5" />
            </button>
            <button type="button" data-testid="work-hub-new-channel" :class="HEADER_ACTION_CLASSES" :title="t('workHub.newChannel')" :aria-label="t('workHub.newChannel')" @click="dialog = {}">
              <Plus class="size-3.5" />
            </button>
          </template>
          <button v-else type="button" :class="HEADER_ACTION_CLASSES" :title="t('sidebar.category.remove')" :aria-label="t('sidebar.category.remove')" @click="categories.remove(projectId, group.id)">
            <Trash2 class="size-3" />
          </button>
        </div>
      </div>
      <template v-if="!closedGroups[group.id]">
        <SidebarChannelRow v-if="group.id === DEFAULT_CATEGORY_ID" :project-id="projectId" :name="GENERAL_CHANNEL_NAME" :target="GENERAL_CHANNEL_NAME" />
        <div v-for="channel in group.channels" :key="channel.id" class="group relative" @contextmenu.prevent="openMoveMenu(channel, $event)">
          <SidebarChannelRow :project-id="projectId" :name="channel.name" :target="channel.id" />
          <ChannelMenu
            :name="channel.name"
            @edit="dialog = { channel }"
            @archive="changeChannel(channel, () => channels.setArchived(channel.id, true), true)"
            @remove="changeChannel(channel, () => channels.remove(channel.id), true)"
          />
        </div>
      </template>
    </section>

    <div v-if="creating" class="mt-2 flex">
      <InlineNameForm :placeholder="t('sidebar.category.name')" :submit-label="t('sidebar.category.create')" @submit="createCategory" @cancel="creating = false" />
    </div>

    <section v-if="channels.archivedChannels.length > 0" class="mt-2">
      <button type="button" :class="[ROW_CLASSES, 'pl-1.5 text-muted hover:bg-hover hover:text-ink']" :aria-expanded="!closedGroups[ARCHIVED_GROUP_ID]" @click="toggleGroup(ARCHIVED_GROUP_ID)">
        <UiIcon :icon="closedGroups[ARCHIVED_GROUP_ID] ? ChevronRight : ChevronDown" :size="12" class="shrink-0" />
        {{ t('sidebar.archivedChannels', { count: channels.archivedChannels.length }) }}
      </button>
      <template v-if="!closedGroups[ARCHIVED_GROUP_ID]">
        <div v-for="channel in channels.archivedChannels" :key="channel.id" class="group relative opacity-75">
          <SidebarChannelRow :project-id="projectId" :name="channel.name" :target="channel.id" />
          <ChannelMenu
            :name="channel.name"
            archived
            @edit="dialog = { channel }"
            @archive="changeChannel(channel, () => channels.setArchived(channel.id, false), false)"
            @remove="changeChannel(channel, () => channels.remove(channel.id), true)"
          />
        </div>
      </template>
    </section>

    <UiNotice v-if="failure" class="mt-2" :text="failure" @close="failure = null" />
    <MoveChannelMenu v-if="moving" :key="moving.channel.id" :x="moving.x" :y="moving.y" :categories="groups" @move="moveTo" @close="moving = null" />
    <ChannelDialog v-if="dialog" :channel="dialog.channel" @close="dialog = null" />
  </div>
</template>
