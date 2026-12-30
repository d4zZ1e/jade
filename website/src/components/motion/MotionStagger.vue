<script setup lang="ts">
import { computed, provide, toRef } from 'vue'
import { useReducedMotion } from 'motion-v'
import { motionDistance, motionStagger } from '@/theme/motion'
import type { MotionDirection } from '@/theme/motion'
import { motionStaggerKey } from './stagger-context'
import type { MotionStaggerContext } from './stagger-context'
import { Motion } from './motion-component'

const props = withDefaults(
  defineProps<{
    as?: string
    stagger?: number
    delay?: number
    distance?: number
    direction?: MotionDirection
    amount?: number
    once?: boolean
  }>(),
  {
    as: 'div',
    stagger: motionStagger.gap,
    delay: 0,
    distance: motionDistance.md,
    direction: 'up',
    amount: motionStagger.amount,
    once: true,
  },
)

const reduced = useReducedMotion()

const context: MotionStaggerContext = {
  direction: computed(() => props.direction),
  distance: toRef(props, 'distance'),
  reduced,
}
provide(motionStaggerKey, context)

const variants = computed(() => ({
  hidden: {},
  visible: {
    transition: reduced.value ? {} : { staggerChildren: props.stagger, delayChildren: props.delay },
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
