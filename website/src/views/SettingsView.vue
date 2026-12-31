<script setup lang="ts">
import { storeToRefs } from 'pinia'
import { NRadio, NRadioGroup } from 'naive-ui'
import FeedbackPreview from '@/components/FeedbackPreview.vue'
import { useAppearanceStore } from '@/stores/appearance'
import type { ThemeMode } from '@/stores/appearance'

const appearance = useAppearanceStore()
const { mode, isDark } = storeToRefs(appearance)
const options: { value: ThemeMode; title: string; description: string }[] = [
  { value: 'light', title: '浅色', description: '清晰明亮，适合日间工作' },
  { value: 'dark', title: '深色', description: '柔和低光，专注当前内容' },
  { value: 'system', title: '跟随系统', description: '随设备外观自动调整' },
]
const setTheme = (value: string | number) => {
  if (value === 'light' || value === 'dark' || value === 'system') appearance.setMode(value)
}
</script>

<template>
  <div class="page-heading">
    <span class="eyebrow">PREFERENCES</span>
    <h1>让工作台更适合你</h1>
    <p>选择舒适的外观。每一次切换，都会应用到整个工作台。</p>
  </div>
  <div class="stack">
    <section class="panel" aria-labelledby="appearance-title">
      <div class="panel-header">
        <div>
          <h2 id="appearance-title">界面外观</h2>
          <p>为你的工作环境选择一个主题。</p>
        </div>
        <span class="section-number" aria-hidden="true">01</span>
      </div>
      <NRadioGroup
        class="theme-options"
        name="appearance"
        aria-label="主题模式"
        :value="mode"
        @update:value="setTheme"
      >
        <NRadio
          v-for="option in options"
          :key="option.value"
          :value="option.value"
          class="theme-option"
          :class="{ selected: mode === option.value }"
        >
          <span class="option-title">{{ option.title }}</span>
          <span class="option-description">{{ option.description }}</span>
        </NRadio>
      </NRadioGroup>
      <p class="preference-status" role="status">
        当前界面：{{ isDark ? '深色' : '浅色'
        }}{{ mode === 'system' ? '，跟随系统自动调整' : '，使用你的选择' }}。
      </p>
      <p class="muted preference-note">
        偏好会尝试保存在本机浏览器；存储不可用时，仅在当前会话内生效。
      </p>
    </section>
    <section class="panel" aria-labelledby="feedback-title">
      <div class="panel-header">
        <div>
          <h2 id="feedback-title">全局反馈</h2>
          <p>体验跟随当前主题的消息与对话框。</p>
        </div>
        <span class="section-number" aria-hidden="true">02</span>
      </div>
      <FeedbackPreview />
    </section>
  </div>
</template>

<style scoped>
.theme-options {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 16px;
  width: 100%;
}
.theme-option {
  margin: 0;
  padding: 20px 16px;
  border: 1px solid var(--color-control-border);
  border-radius: var(--radius-control, 8px);
  align-items: flex-start;
  transition:
    background-color 150ms,
    border-color 150ms;
}
.theme-option.selected {
  border-color: var(--color-primary);
  background: color-mix(in srgb, var(--color-primary) 6%, var(--color-surface));
}
.option-title {
  display: block;
  color: var(--color-text);
  font-weight: 600;
}
.option-description {
  display: block;
  margin-top: 8px;
  color: var(--color-text-muted);
  font-size: 14px;
}
.preference-status {
  margin-top: 24px;
}
.preference-note {
  font-size: 14px;
  margin-top: 8px;
}
@media (max-width: 767px) {
  .theme-options {
    grid-template-columns: 1fr;
  }
}
</style>
