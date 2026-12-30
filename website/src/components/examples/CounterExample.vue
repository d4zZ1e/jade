<script setup lang="ts">
import { storeToRefs } from 'pinia'
import { NButton } from 'naive-ui'
import { useCounterStore } from '@/stores/counter'
import MotionNumber from '@/components/motion/MotionNumber.vue'

const counter = useCounterStore()
const { count } = storeToRefs(counter)
</script>

<template>
  <section class="panel" aria-labelledby="counter-title">
    <div class="panel-header">
      <div>
        <h2 id="counter-title">一个状态，多处同步</h2>
        <p>在这里增加计数，再切换页面看看。</p>
      </div>
      <span class="technology-label">Pinia</span>
    </div>
    <div class="counter-body">
      <p class="counter-value">
        <span class="sr-only" aria-live="polite" aria-atomic="true">共享计数：{{ count }} 次</span>
        <MotionNumber data-testid="shared-count" aria-hidden="true" :value="count" />
        <span class="counter-unit" aria-hidden="true">次</span>
      </p>
      <div class="button-row">
        <NButton @click="counter.increment">增加计数</NButton>
        <NButton quaternary @click="counter.reset">重置计数</NButton>
      </div>
    </div>
    <p class="counter-note muted">跨页共享 · 刷新重置 · 不影响主题偏好</p>
  </section>
</template>

<style scoped>
.counter-body {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 24px;
}
.counter-value {
  font-size: 48px;
  font-weight: 550;
  font-variant-numeric: tabular-nums;
  line-height: 1.2;
}
.counter-unit {
  font-size: 14px;
  font-weight: 400;
  margin-left: 12px;
  color: var(--color-text-muted);
}
.counter-note {
  font-size: 12px;
  margin-top: 24px;
}
</style>
