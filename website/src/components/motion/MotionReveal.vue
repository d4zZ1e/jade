<script setup lang="ts">
import { computed } from 'vue'
import { useReducedMotion } from 'motion-v'
import {
  motionDistance,
  motionDuration,
  motionEasing,
  motionStagger,
  getMotionOffset,
} from '@/theme/motion'
import type { MotionDirection } from '@/theme/motion'
import { Motion } from './motion-component'

const props = withDefaults(
  defineProps<{
    as?: string
    direction?: MotionDirection
    distance?: number
    delay?: number
    duration?: number
    amount?: number
    once?: boolean
  }>(),
  {
    as: 'div',
    direction: 'up',
    distance: motionDistance.md,
    delay: 0,
    duration: motionDuration.reveal,
    amount: motionStagger.amount,
    once: true,
  },
)

const reduced = useReducedMotion()

const variants = computed(() => ({
  hidden: reduced.value
    ? { opacity: 1 }
    : { opacity: 0, ...getMotionOffset(props.direction, props.distance) },
  visible: {
    opacity: 1,
    x: 0,
    y: 0,
    transition: {
      duration: reduced.value ? 0 : props.duration,
      delay: reduced.value ? 0 : props.delay,
      ease: motionEasing.standard,
    },
  },
}))

const viewport = computed(() => ({ once: props.once, amount: props.amount }))
</script>

<template>
  <Motion
    :as="as"
    :initial="'hidden'"
    :while-in-view="'visible'"
    :variants="variants"
    :viewport="viewport"
  >
    <slot />
  </Motion>
</template>
