<script setup lang="ts">
import { computed } from 'vue'
import UserReplyNote from '../../workHub/ephemeral/UserReplyNote.vue'
import ActivityRun from '../ActivityRun.vue'
import type { VokiaMessage } from '../events'
import TurnPlanCard from '../TurnPlanCard.vue'
import { statusOfTurnPlan, useTurnPlans } from '../useTurnPlans'
import WorkStepsAccordion from '../WorkStepsAccordion.vue'
import { messagePlanOf } from './messagePlan'

const props = defineProps<{ message: VokiaMessage; workSteps: boolean; planClass?: string }>()

const turnPlans = useTurnPlans()
const plan = computed(() => messagePlanOf(props.message))
const planStatus = computed(() =>
  plan.value
    ? statusOfTurnPlan(plan.value, { active: false, replaced: turnPlans.isMessagePlanReplaced(props.message) })
    : 'completed',
)
</script>

<template>
  <UserReplyNote v-if="message.activity?.userReply" :text="message.activity.userReply" />
  <TurnPlanCard v-if="plan" :plan="plan" :status="planStatus" :class="planClass" />
  <ActivityRun v-if="message.activity" :activity="message.activity" />
  <WorkStepsAccordion
    v-if="workSteps"
    :project-id="message.projectId"
    :agent="message.from"
    :card-id="message.itemId"
    :activity="message.activity"
    :provider="message.usage?.provider"
    :is-fallback="message.usage?.isFallback"
    :message-time="message.time"
  />
</template>
