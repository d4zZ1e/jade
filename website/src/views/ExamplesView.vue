<script setup lang="ts">
import CounterExample from '@/components/examples/CounterExample.vue'
import FormExample from '@/components/examples/FormExample.vue'
import DataExample from '@/components/examples/DataExample.vue'
import MotionExample from '@/components/examples/MotionExample.vue'
import MotionStagger from '@/components/motion/MotionStagger.vue'
import MotionStaggerItem from '@/components/motion/MotionStaggerItem.vue'
</script>

<template>
  <div class="page-heading">
    <span class="eyebrow">PLAYGROUND</span>
    <h1>让想法，变成可用的交互</h1>
    <p>从共享状态到表单反馈，在这里体验完整的开发闭环。所有示例均使用本地模拟。</p>
  </div>
  <MotionStagger as="div" class="stack">
    <MotionStaggerItem><CounterExample /></MotionStaggerItem>
    <MotionStaggerItem><FormExample /></MotionStaggerItem>
    <MotionStaggerItem><DataExample /></MotionStaggerItem>
    <MotionStaggerItem><MotionExample /></MotionStaggerItem>
  </MotionStagger>
</template>
