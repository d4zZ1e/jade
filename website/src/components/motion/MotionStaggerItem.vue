<script setup lang="ts">
import { computed, inject } from 'vue'
import { useReducedMotion } from 'motion-v'
import { getMotionOffset, motionDuration, motionEasing, motionDistance } from '@/theme/motion'
import type { MotionDirection } from '@/theme/motion'
import { motionStaggerKey } from './stagger-context'
import { Motion } from './motion-component'

const props = withDefaults(
  defineProps<{
    as?: string
    direction?: MotionDirection
    distance?: number
  }>(),
  {
    as: 'div',
    direction: undefined,
    distance: undefined,
  },
)

const fallbackReduced = useReducedMotion()
const context = inject(motionStaggerKey, null)
const reduced = computed(() => context?.reduced.value ?? fallbackReduced.value)
const direction = computed(() => props.direction ?? context?.direction.value ?? 'up')
const distance = computed(() => props.distance ?? context?.distance.value ?? motionDistance.md)

const variants = computed(() => {
  if (reduced.value) {
    return {
      hidden: { opacity: 1 },
      visible: { opacity: 1, transition: { duration: 0 } },
    }
  }
  return {
    hidden: { opacity: 0, ...getMotionOffset(direction.value, distance.value) },
    visible: {
      opacity: 1,
      x: 0,
      y: 0,
      transition: { duration: motionDuration.reveal, ease: motionEasing.standard },
    },
  }
})
</script>

<template>
  <Motion :as="as" :variants="variants">
    <slot />
  </Motion>
</template>
