<script setup lang="ts">
import { computed } from 'vue'
import { AnimatePresence, useReducedMotion } from 'motion-v'
import { motionDistance, motionDuration, motionEasing } from '@/theme/motion'
import { Motion } from './motion-component'

defineOptions({ inheritAttrs: false })

const props = withDefaults(defineProps<{ routeKey: string; duration?: number }>(), {
  duration: motionDuration.page,
})

const reduced = useReducedMotion()

const variants = computed(() =>
  reduced.value
    ? {
        initial: { opacity: 1, y: 0 },
        enter: { opacity: 1, y: 0, transition: { duration: 0 } },
        exit: { opacity: 1, y: 0, transition: { duration: 0 } },
      }
    : {
        initial: { opacity: 0, y: motionDistance.sm },
        enter: {
          opacity: 1,
          y: 0,
          transition: { duration: props.duration, ease: motionEasing.standard },
        },
        exit: {
          opacity: 0,
          y: -motionDistance.sm / 2,
          transition: { duration: motionDuration.exit, ease: motionEasing.exit },
        },
      },
)
</script>

<template>
  <AnimatePresence :mode="'wait'" :initial="true">
    <Motion
      :key="routeKey"
      class="motion-page"
      v-bind="$attrs"
      :variants="variants"
      :initial="'initial'"
      :animate="'enter'"
      :exit="'exit'"
    >
      <slot />
    </Motion>
  </AnimatePresence>
</template>
