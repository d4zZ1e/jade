<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useReducedMotion } from 'motion-v'
import { motionDuration, motionEasing } from '@/theme/motion'
import { Motion } from './motion-component'

const props = withDefaults(defineProps<{ open: boolean; duration?: number }>(), {
  duration: motionDuration.collapse,
})

const reduced = useReducedMotion()
const inner = ref<HTMLElement>()
const contentHeight = ref(0)
let observer: ResizeObserver | undefined

const measure = () => {
  contentHeight.value = inner.value?.scrollHeight ?? 0
}

onMounted(() => {
  measure()
  if (typeof ResizeObserver === 'undefined' || !inner.value) return
  observer = new ResizeObserver(measure)
  observer.observe(inner.value)
})

onBeforeUnmount(() => {
  observer?.disconnect()
  observer = undefined
})

watch(
  () => props.open,
  () => {
    measure()
  },
)

const target = computed(() => ({
  height: props.open ? contentHeight.value : 0,
  opacity: props.open ? 1 : 0,
}))

const transition = computed(() =>
  reduced.value ? { duration: 0 } : { duration: props.duration, ease: motionEasing.standard },
)
</script>

<template>
  <Motion
    class="motion-collapse"
    :initial="false"
    :animate="target"
    :transition="transition"
    :inert="open ? undefined : true"
    :aria-hidden="open ? undefined : 'true'"
  >
    <div ref="inner" class="motion-collapse-inner">
      <slot :open="open" />
    </div>
  </Motion>
</template>
