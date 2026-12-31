<script setup lang="ts">
import { computed } from 'vue'
import { AnimatePresence, useReducedMotion } from 'motion-v'
import { motionDistance, motionDuration, motionEasing, motionScale } from '@/theme/motion'
import type { AnimationType } from '@/stores/settings'
import { Motion } from './motion-component'

defineOptions({ inheritAttrs: false })

const props = withDefaults(
  defineProps<{ routeKey: string; type?: AnimationType; duration?: number }>(),
  {
    type: 'slide',
    duration: motionDuration.page,
  },
)

const reduced = useReducedMotion()

const variants = computed(() => {
  if (reduced.value || props.type === 'none') {
    return {
      initial: { opacity: 1 },
      enter: { opacity: 1, transition: { duration: 0 } },
      exit: { opacity: 1, transition: { duration: 0 } },
    }
  }
  if (props.type === 'fade') {
    return {
      initial: { opacity: 0 },
      enter: {
        opacity: 1,
        transition: { duration: props.duration, ease: motionEasing.standard },
      },
      exit: {
        opacity: 0,
        transition: { duration: motionDuration.exit, ease: motionEasing.exit },
      },
    }
  }
  if (props.type === 'zoom') {
    return {
      initial: { opacity: 0, scale: motionScale.zoom },
      enter: {
        opacity: 1,
        scale: 1,
        transition: { duration: props.duration, ease: motionEasing.standard },
      },
      exit: {
        opacity: 0,
        scale: motionScale.exit,
        transition: { duration: motionDuration.exit, ease: motionEasing.exit },
      },
    }
  }
  return {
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
  }
})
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
