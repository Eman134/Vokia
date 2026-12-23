<script setup lang="ts">
import { computed } from 'vue'
import { DEFAULT_JITTER, sketchScribble } from '../../../ui/sketch/sketchPath'
import AgentPortrait from '../../team/AgentPortrait.vue'
import { useRoster } from '../../team/useRoster'
import { FLOW_GEOMETRY, hashSeed, type FlowPlacement, type PortSide } from '../flowGraph'
import { VIEW_COPY } from '../orchestrationLabels'
import type { FlowNodeConfig } from '../useFlowDraft'
import {
  NODE_GROUP_CLASSES,
  NODE_RADIUS,
  NODE_SELECTED_WIDTH,
  NODE_STROKE_WIDTH,
  nodeFillClass,
  nodeStrokeClass,
} from './flowCanvasStyle'
import FlowNodePorts from './FlowNodePorts.vue'
import { agentSketch } from './nodeSketch'

const SHADOW_OFFSET = 3
const ERROR_SCRIBBLE_SIZE = { width: 22, height: 10 }
const ERROR_SCRIBBLE_INSET = 28
const ERROR_SCRIBBLE_TOP = 6
const PORTRAIT_SIZE = 28
const PORTRAIT_INSET = 10
const TEXT_X_OFFSET = 46
const NAME_DY = 26
const ROLE_DY = 41
const SUMMARY_DY = 62
const SUMMARY_ICON_SIZE = 14
const SUMMARY_ICON_STROKE = 1.2
const SUMMARY_TEXT = { x: 18, y: 10.5 }
const WORKTREES_OFFSET = 90
const LEADER_PILL = { width: 48, height: 18, radius: 9, offset: 9, baseline: 4 }
const INSTANCES_ICON = 'M1.5 4h7v7h-7zM4.5 1.5h8v8'
const WORKTREES_ICON = 'M3.5 1.5v11M10.5 1.5v3.5c0 2-7 1.5-7 4.5'
const ERROR_SCRIBBLE = sketchScribble(ERROR_SCRIBBLE_SIZE.width, ERROR_SCRIBBLE_SIZE.height, hashSeed('node-error'), DEFAULT_JITTER)
const PROBLEM_SEPARATOR = ' — '

const props = defineProps<{
  node: FlowPlacement
  config: FlowNodeConfig
  problems: readonly string[] | undefined
  highlighted: boolean
  leader: boolean
  showPorts: boolean
}>()
const emit = defineEmits<{
  grab: [event: PointerEvent]
  hover: [inside: boolean]
  select: []
  startLink: [side: PortSide, event: PointerEvent]
}>()

const roster = useRoster()
const left = computed(() => props.node.x - FLOW_GEOMETRY.nodeWidth / 2)
const top = computed(() => props.node.y - FLOW_GEOMETRY.nodeHeight / 2)
const hasProblem = computed(() => (props.problems?.length ?? 0) > 0)
const summaryY = computed(() => top.value + SUMMARY_DY - SUMMARY_ICON_SIZE / 2 - 1)
const pillX = computed(() => left.value + FLOW_GEOMETRY.nodeWidth - LEADER_PILL.width + LEADER_PILL.offset / 2)
</script>

<template>
  <g
    role="button"
    tabindex="0"
    :aria-label="roster.nameOf(node.agent)"
    :class="NODE_GROUP_CLASSES"
    @pointerdown="emit('grab', $event)"
    @pointerenter="emit('hover', true)"
    @pointerleave="emit('hover', false)"
    @dblclick.stop="emit('select')"
    @keydown.enter.prevent="emit('select')"
    @keydown.space.prevent="emit('select')"
  >
    <title v-if="hasProblem">{{ problems?.join(PROBLEM_SEPARATOR) }}</title>
    <rect
      :x="left + SHADOW_OFFSET"
      :y="top + SHADOW_OFFSET"
      :width="FLOW_GEOMETRY.nodeWidth"
      :height="FLOW_GEOMETRY.nodeHeight"
      :rx="NODE_RADIUS"
      class="fill-graphite-soft"
    />
    <rect :x="left" :y="top" :width="FLOW_GEOMETRY.nodeWidth" :height="FLOW_GEOMETRY.nodeHeight" :rx="NODE_RADIUS" :class="nodeFillClass(hasProblem, highlighted)" />
    <path
      :d="agentSketch(node.agent)"
      :transform="`translate(${left} ${top})`"
      fill="none"
      stroke-linecap="round"
      :stroke-width="highlighted || leader ? NODE_SELECTED_WIDTH : NODE_STROKE_WIDTH"
      :class="nodeStrokeClass(hasProblem, highlighted || leader)"
      pointer-events="none"
    />
    <path
      v-if="hasProblem"
      :d="ERROR_SCRIBBLE"
      :transform="`translate(${left + FLOW_GEOMETRY.nodeWidth - ERROR_SCRIBBLE_INSET} ${top + ERROR_SCRIBBLE_TOP})`"
      fill="none"
      stroke-linecap="round"
      class="stroke-danger"
      :stroke-width="NODE_STROKE_WIDTH"
      pointer-events="none"
    />
    <foreignObject :x="left + PORTRAIT_INSET" :y="top + (FLOW_GEOMETRY.nodeHeight - PORTRAIT_SIZE) / 2" :width="PORTRAIT_SIZE" :height="PORTRAIT_SIZE">
      <AgentPortrait :who="node.agent" :size="PORTRAIT_SIZE" live animated />
    </foreignObject>
    <text :x="left + TEXT_X_OFFSET" :y="top + NAME_DY" class="fill-ink text-control font-semibold">{{ roster.nameOf(node.agent) }}</text>
    <text :x="left + TEXT_X_OFFSET" :y="top + ROLE_DY" class="fill-muted text-small">{{ roster.profileOf(node.agent)?.role ?? '' }}</text>
    <g :transform="`translate(${left + TEXT_X_OFFSET} ${summaryY})`">
      <path :d="INSTANCES_ICON" fill="none" class="stroke-muted" :stroke-width="SUMMARY_ICON_STROKE" />
      <text :x="SUMMARY_TEXT.x" :y="SUMMARY_TEXT.y" class="fill-ink font-mono text-tiny">{{ config.instances }}</text>
    </g>
    <template v-if="leader">
      <g :transform="`translate(${left + TEXT_X_OFFSET + WORKTREES_OFFSET} ${summaryY})`">
        <path :d="WORKTREES_ICON" fill="none" class="stroke-muted" :stroke-width="SUMMARY_ICON_STROKE" />
        <text :x="SUMMARY_TEXT.x" :y="SUMMARY_TEXT.y" class="fill-ink font-mono text-tiny">{{ config.worktrees }}</text>
      </g>
      <rect :x="pillX" :y="top - LEADER_PILL.offset" :width="LEADER_PILL.width" :height="LEADER_PILL.height" :rx="LEADER_PILL.radius" class="fill-accent" />
      <text
        :x="pillX + LEADER_PILL.width / 2"
        :y="top - LEADER_PILL.offset + LEADER_PILL.height / 2 + LEADER_PILL.baseline"
        text-anchor="middle"
        class="fill-surface text-tiny font-semibold"
      >
        {{ VIEW_COPY.leaderBadge }}
      </text>
    </template>
    <FlowNodePorts v-if="showPorts" :center="node" @start-link="(side, event) => emit('startLink', side, event)" />
  </g>
</template>
