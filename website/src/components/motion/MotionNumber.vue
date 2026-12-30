<script setup lang="ts">
import { onBeforeUnmount, ref, watch } from 'vue'
import { useMotionValue, useReducedMotion, useSpring } from 'motion-v'
import { motionSpring } from '@/theme/motion'

const props = defineProps<{ value: number }>()

const reduced = useReducedMotion()
const canAnimate = typeof window !== 'undefined' && typeof window.matchMedia === 'function'
const source = useMotionValue(props.value)
const spring = useSpring(source, motionSpring)
const display = ref(Math.round(props.value))

const stop = spring.on('change', (latest) => {
  display.value = Math.round(latest)
})

onBeforeUnmount(stop)

watch(
  () => props.value,
  (value) => {
    if (reduced.value || !canAnimate) {
      source.jump(value)
      spring.jump(value)
      display.value = Math.round(value)
      return
    }
    source.set(value)
  },
)

watch(reduced, (isReduced) => {
  if (!isReduced) return
  source.jump(props.value)
  spring.jump(props.value)
  display.value = Math.round(props.value)
})
</script>

<template>
  <span>{{ display }}</span>
</template>
