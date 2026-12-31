<script setup lang="ts">
import { RouterLink } from 'vue-router'
import CounterExample from '@/components/examples/CounterExample.vue'
import AppIcon from '@/components/AppIcon.vue'
import MotionReveal from '@/components/motion/MotionReveal.vue'
import MotionStagger from '@/components/motion/MotionStagger.vue'
import MotionStaggerItem from '@/components/motion/MotionStaggerItem.vue'

const technologies = [
  { name: 'Vue 3', category: '界面', description: '组合式组件，让关注点保持清晰。' },
  { name: 'TypeScript', category: '类型', description: '严格类型，让每一处边界更明确。' },
  { name: 'Pinia', category: '状态', description: '轻量共享，让页面之间自然同步。' },
  { name: 'Naive UI', category: '组件', description: '成熟组件，统一交互与视觉反馈。' },
]
const commands = [
  { command: 'pnpm dev', label: '启动本地开发' },
  { command: 'pnpm typecheck', label: '检查类型边界' },
  { command: 'pnpm test:unit', label: '运行行为单测' },
  { command: 'pnpm build', label: '构建生产产物' },
]
</script>

<template>
  <section class="welcome" aria-labelledby="welcome-title">
    <div>
      <span class="eyebrow">YOUR NEXT PROJECT STARTS HERE</span>
      <h1 id="welcome-title">
        为下一次开发，
        <br />
        <span>准备一个清晰的起点。</span>
      </h1>
      <p class="welcome-description">工程基础已经搭好。把精力留给真正重要的产品与体验。</p>
      <div class="welcome-actions">
        <RouterLink to="/examples" class="welcome-button control-ripple">
          查看组件示例
          <AppIcon name="arrow" />
        </RouterLink>
        <span>本地模拟，无需后端</span>
      </div>
    </div>
    <div class="welcome-mark" aria-hidden="true">
      <AppIcon name="jade" :size="80" />
      <span>JADE / 0.1</span>
    </div>
  </section>
  <section aria-labelledby="stack-title" class="technology-section">
    <MotionReveal class="section-heading">
      <h2 id="stack-title">一套熟悉的技术，协同工作</h2>
      <span class="section-number">THE FOUNDATION</span>
    </MotionReveal>
    <MotionStagger as="div" class="technology-grid">
      <MotionStaggerItem
        v-for="(technology, index) in technologies"
        :key="technology.name"
        as="article"
        class="technology-card"
      >
        <div class="technology-top">
          <span>{{ technology.category }}</span>
          <span class="section-number">0{{ index + 1 }}</span>
        </div>
        <h3>{{ technology.name }}</h3>
        <p>{{ technology.description }}</p>
      </MotionStaggerItem>
    </MotionStagger>
  </section>
  <div class="home-grid">
    <CounterExample />
    <section class="panel" aria-labelledby="commands-title">
      <div class="panel-header">
        <div>
          <h2 id="commands-title">常用命令，随手可用</h2>
          <p>从启动到交付，让工作保持流畅。</p>
        </div>
        <AppIcon name="code" />
      </div>
      <MotionStagger as="dl" class="commands">
        <MotionStaggerItem v-for="item in commands" :key="item.command" as="div">
          <dt>
            <code>{{ item.command }}</code>
          </dt>
          <dd>{{ item.label }}</dd>
        </MotionStaggerItem>
      </MotionStagger>
    </section>
  </div>
  <MotionReveal as="section" class="extension-note" aria-labelledby="extension-title">
    <AppIcon name="examples" />
    <div>
      <h2 id="extension-title">从一个页面，长成你的应用。</h2>
      <p>
        在
        <code>src/views/</code>
        添加页面，在
        <code>src/stores/</code>
        共享状态，在
        <code>src/theme/</code>
        维护外观。
      </p>
    </div>
  </MotionReveal>
</template>

<style scoped>
.welcome {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: center;
  gap: 32px;
  padding: 16px 0 40px;
  border-bottom: 1px solid var(--color-divider);
}
.welcome h1 {
  line-height: 1.55;
}
.welcome h1 span {
  color: var(--color-primary);
}
.welcome-description {
  margin-top: 16px;
  color: var(--color-text-muted);
  max-width: 50ch;
}
.welcome-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 16px;
  margin-top: 24px;
}
.welcome-actions > span {
  font-size: 12px;
  color: var(--color-text-muted);
}
.welcome-button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 16px;
  min-height: 44px;
  padding: 10px 20px;
  text-decoration: none;
  background: var(--color-primary);
  color: var(--color-on-primary);
  border-radius: var(--radius-control, 8px);
  transition: background-color 150ms;
}
.welcome-button:hover {
  background: color-mix(in srgb, var(--color-primary) 90%, var(--color-text));
}
.welcome-mark {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  width: 160px;
  height: 160px;
  border: 1px solid var(--color-divider);
  border-radius: var(--radius-card, 8px);
  color: var(--color-primary);
  background: var(--color-surface);
}
.welcome-mark span {
  margin-top: 16px;
  color: var(--color-text-muted);
  font-family: ui-monospace, monospace;
  font-size: 10px;
  letter-spacing: 0.12em;
}
.technology-section {
  margin: 32px 0 24px;
}
.section-heading {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 16px;
  margin-bottom: 16px;
}
.technology-grid {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 16px;
}
.technology-card {
  padding: 20px;
  background: var(--color-surface);
  border: 1px solid var(--color-divider);
  border-radius: var(--radius-card, 8px);
}
.technology-top {
  display: flex;
  justify-content: space-between;
  gap: 8px;
  font-size: 12px;
  color: var(--color-text-muted);
  margin-bottom: 20px;
}
.technology-card h3 {
  font-size: 18px;
}
.technology-card p {
  font-size: 14px;
  margin-top: 8px;
  color: var(--color-text-muted);
}
.home-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 24px;
}
.commands {
  margin: 0;
  font-size: 12px;
}
.commands > div {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 8px;
  border-bottom: 1px solid var(--color-divider);
  padding: 10px 0;
}
.commands > div:first-child {
  padding-top: 0;
}
.commands > div:last-child {
  border: 0;
  padding-bottom: 0;
}
.commands code {
  font-size: 13px;
}
.commands dd {
  margin: 0;
  color: var(--color-text-muted);
}
.extension-note {
  display: flex;
  gap: 16px;
  padding: 24px 0 0;
  margin-top: 24px;
  border-top: 1px solid var(--color-divider);
}
.extension-note > svg {
  flex: 0 0 auto;
  margin-top: 4px;
  color: var(--color-primary);
}
.extension-note h2 {
  font-size: 16px;
}
.extension-note p {
  color: var(--color-text-muted);
  font-size: 14px;
  margin-top: 8px;
}
.extension-note code {
  font-size: 12px;
}
@media (max-width: 1023px) {
  .technology-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .home-grid {
    grid-template-columns: 1fr;
  }
}
@media (max-width: 767px) {
  .welcome {
    grid-template-columns: 1fr;
    padding: 8px 0 32px;
  }
  .welcome-mark {
    display: none;
  }
  .technology-card {
    padding: 16px;
  }
  .section-heading > .section-number {
    display: none;
  }
}
</style>
