<script setup lang="ts">
import { computed } from 'vue'
import { safePrototypeTag, sanitizePrototypeStyle, type PrototypeFrame } from './prototypeTypes'

defineOptions({ name: 'PrototypeNodeView' })

const props = defineProps<{
  frame: PrototypeFrame
  nodeId: string
  selectedLayerId: string | null
  selectedFrameId: string | null
}>()

const emit = defineEmits<{
  select: [payload: { frameId: string; layerId: string; tag: string; element: HTMLElement }]
}>()

const node = computed(() => props.frame.nodes[props.nodeId])
const tag = computed(() => safePrototypeTag(node.value?.tag))
const inlineStyle = computed(() => sanitizePrototypeStyle(node.value?.style))
const isSelected = computed(
  () => props.selectedFrameId === props.frame.id && props.selectedLayerId === props.nodeId,
)

function onClick(event: MouseEvent): void {
  event.stopPropagation()
  const target = event.currentTarget as HTMLElement | null
  if (!target || !node.value) return
  emit('select', {
    frameId: props.frame.id,
    layerId: props.nodeId,
    tag: tag.value,
    element: target,
  })
}
</script>

<template>
  <component
    :is="tag"
    v-if="node"
    :type="tag === 'button' ? 'button' : undefined"
    :data-layer-id="nodeId"
    :style="inlineStyle"
    class="relative cursor-pointer rounded-[var(--p-radius)] transition-shadow hover:outline-[1.5px] hover:outline-offset-2 hover:outline-accent/55"
    :class="isSelected ? 'outline-2 outline-offset-2 outline-accent' : ''"
    @click="onClick"
  >
    <span
      v-if="isSelected"
      class="pointer-events-none absolute -top-5 -left-0.5 z-10 rounded-sm bg-accent px-1.5 py-0.5 font-mono text-[10px] font-semibold whitespace-nowrap text-accent-ink"
    >
      #{{ nodeId }} · {{ tag }}
    </span>
    <template v-if="node.children && node.children.length > 0">
      <PrototypeNodeView
        v-for="childId in node.children"
        :key="childId"
        :frame="frame"
        :node-id="childId"
        :selected-layer-id="selectedLayerId"
        :selected-frame-id="selectedFrameId"
        @select="emit('select', $event)"
      />
    </template>
    <template v-else>{{ node.text ?? '' }}</template>
  </component>
</template>
