<script setup lang="ts">
import { ref } from 'vue'
import { NButton } from 'naive-ui'
import MotionCollapse from '@/components/motion/MotionCollapse.vue'
import MotionStagger from '@/components/motion/MotionStagger.vue'
import MotionStaggerItem from '@/components/motion/MotionStaggerItem.vue'
import { motionDuration, motionEasing, motionStagger } from '@/theme/motion'

const toMilliseconds = (seconds: number): number => Math.round(seconds * 1000)

const previews = [
  { tag: 'MotionPage', title: '页面切换', description: '路由切换时淡入上移，离开时快速淡出。' },
  { tag: 'MotionReveal', title: '滚动显现', description: '进入视口后按方向淡入滑入，只播放一次。' },
  {
    tag: 'MotionStagger',
    title: '列表交错',
    description: `子项按 ${toMilliseconds(motionStagger.gap)}ms 间隔依次入场，可随时重播。`,
  },
  {
    tag: 'MotionCollapse',
    title: '折叠展开',
    description: '高度与透明度同步过渡，收起后不可聚焦。',
  },
]
const details = [
  {
    term: '时长节奏',
    description: `状态切换 ${toMilliseconds(motionDuration.swap)}ms，页面切换 ${toMilliseconds(motionDuration.page)}ms，元素显现 ${toMilliseconds(motionDuration.reveal)}ms，数字滚动使用近临界阻尼弹簧。`,
  },
  {
    term: '缓动曲线',
    description: `入场使用 [${motionEasing.standard.join(', ')}] 的快速收敛曲线，离场更短，避免打断下一步操作。`,
  },
  {
    term: '减少动态效果',
    description: '跟随系统设置关闭位移、淡入、折叠与数字滚动，直接呈现最终状态与结果。',
  },
]
const replayKey = ref(0)
const expanded = ref(false)
const replay = () => {
  replayKey.value += 1
}
const toggleDetails = () => {
  expanded.value = !expanded.value
}
</script>

<template>
  <section class="panel" aria-labelledby="motion-title">
    <div class="panel-header">
      <div>
        <h2 id="motion-title">动效，让页面变化有迹可循</h2>
        <p>页面转场、滚动显现、交错入场与折叠展开均封装为可复用组件，并共享同一套动效基线。</p>
      </div>
      <span class="technology-label">Motion for Vue</span>
    </div>
    <div class="motion-toolbar">
      <NButton @click="replay">重播列表动画</NButton>
      <NButton :aria-expanded="expanded" aria-controls="motion-details" @click="toggleDetails">
        {{ expanded ? '收起动画说明' : '展开动画说明' }}
      </NButton>
    </div>
    <MotionStagger :key="replayKey" as="div" class="motion-preview-grid">
      <MotionStaggerItem
        v-for="preview in previews"
        :key="preview.tag"
        as="article"
        class="motion-preview-card"
      >
        <span class="motion-preview-tag">{{ preview.tag }}</span>
        <h3>{{ preview.title }}</h3>
        <p>{{ preview.description }}</p>
      </MotionStaggerItem>
    </MotionStagger>
    <MotionCollapse id="motion-details" :open="expanded">
      <dl class="motion-details">
        <div v-for="item in details" :key="item.term">
          <dt>{{ item.term }}</dt>
          <dd>{{ item.description }}</dd>
        </div>
      </dl>
    </MotionCollapse>
  </section>
</template>

<style scoped>
.motion-toolbar {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-bottom: 24px;
}
.motion-preview-grid {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 12px;
}
.motion-preview-card {
  min-width: 0;
  padding: 16px;
  border: 1px solid var(--color-divider);
  border-radius: var(--radius-card, 8px);
  background: var(--color-background);
}
.motion-preview-tag {
  display: block;
  font-family: ui-monospace, monospace;
  font-size: 12px;
  color: var(--color-primary);
}
.motion-preview-card h3 {
  margin-top: 8px;
}
.motion-preview-card p {
  margin-top: 8px;
  font-size: 13px;
  line-height: 1.55;
  color: var(--color-text-muted);
}
.motion-details {
  display: grid;
  gap: 12px;
  margin: 0;
  padding: 16px 0 0;
  border-top: 1px solid var(--color-divider);
}
.motion-details > div {
  display: grid;
  grid-template-columns: 96px minmax(0, 1fr);
  gap: 16px;
}
.motion-details dt {
  font-size: 13px;
  font-weight: 600;
}
.motion-details dd {
  margin: 0;
  font-size: 13px;
  line-height: 1.6;
  color: var(--color-text-muted);
}
@media (max-width: 1023px) {
  .motion-preview-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}
@media (max-width: 767px) {
  .motion-preview-grid {
    grid-template-columns: 1fr;
  }
  .motion-details > div {
    grid-template-columns: 1fr;
    gap: 4px;
  }
}
</style>
