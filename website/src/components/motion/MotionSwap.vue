<script setup lang="ts">
import { computed } from 'vue'
import { AnimatePresence, useReducedMotion } from 'motion-v'
import { motionDistance, motionDuration, motionEasing } from '@/theme/motion'
import { Motion } from './motion-component'

defineOptions({ inheritAttrs: false })

const props = withDefaults(
  defineProps<{
    swapKey: string | number
    as?: string
    duration?: number
    offset?: number
    initial?: boolean
  }>(),
  {
    as: 'div',
    duration: motionDuration.swap,
    offset: motionDistance.xs,
    initial: false,
  },
)

const reduced = useReducedMotion()

const states = computed(() =>
  reduced.value
    ? {
        initial: false as const,
        animate: { opacity: 1, y: 0 },
        exit: undefined,
        transition: { duration: 0 },
      }
    : {
        initial: { opacity: 0, y: props.offset },
        animate: { opacity: 1, y: 0 },
        exit: { opacity: 0, y: -props.offset / 2 },
        transition: { duration: props.duration, ease: motionEasing.standard },
      },
)
</script>

<template>
  <AnimatePresence :mode="'wait'" :initial="initial">
    <Motion
      :key="swapKey"
      :as="as"
      v-bind="$attrs"
      :initial="states.initial"
      :animate="states.animate"
      :exit="states.exit"
      :transition="states.transition"
    >
      <slot />
    </Motion>
  </AnimatePresence>
</template>
