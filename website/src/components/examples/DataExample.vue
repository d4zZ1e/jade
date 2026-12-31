<script setup lang="ts">
import { computed, onMounted } from 'vue'
import { NAlert, NButton, NDataTable, NEmpty, NRadioButton, NRadioGroup, NSkeleton } from 'naive-ui'
import type { DataTableColumns } from 'naive-ui'
import MotionSwap from '@/components/motion/MotionSwap.vue'
import { useDemoRecords } from '@/composables/useDemoRecords'
import type { DemoRecord } from '@/types/demo-record'

const demo = useDemoRecords()
const { scenario, status, records, error } = demo
const formatter = new Intl.DateTimeFormat('zh-CN', {
  month: '2-digit',
  day: '2-digit',
  hour: '2-digit',
  minute: '2-digit',
  hour12: false,
})
const columns: DataTableColumns<DemoRecord> = [
  { title: '名称', key: 'name', minWidth: 220 },
  { title: '状态', key: 'status', width: 120 },
  {
    title: '更新时间',
    key: 'updatedAt',
    width: 180,
    render: (row) => formatter.format(new Date(row.updatedAt)),
  },
]
const rowKey = (row: DemoRecord) => row.id
const contentKey = computed(() => {
  if (status.value === 'idle' || status.value === 'loading') return 'loading'
  if (status.value === 'error') return 'error'
  if (!records.value.length) return 'empty'
  return `ready:${scenario.value}`
})
const selectScenario = (value: string | number) => {
  if (value === 'normal' || value === 'empty' || value === 'error') void demo.load(value)
}
onMounted(() => {
  void demo.load()
})
</script>

<template>
  <section class="panel" aria-labelledby="data-title">
    <div class="panel-header">
      <div>
        <h2 id="data-title">每一种状态，都有回应</h2>
        <p>切换演示场景，检查数据加载与恢复路径。</p>
      </div>
      <span class="technology-label">Async / Mock</span>
    </div>
    <div class="data-toolbar">
      <span id="scenario-label">演示场景</span>
      <NRadioGroup
        :value="scenario"
        name="scenario"
        aria-labelledby="scenario-label"
        @update:value="selectScenario"
      >
        <NRadioButton value="normal">正常</NRadioButton>
        <NRadioButton value="empty">空数据</NRadioButton>
        <NRadioButton value="error">加载失败</NRadioButton>
      </NRadioGroup>
      <NButton :disabled="status === 'loading'" @click="demo.load()">重新加载</NButton>
    </div>
    <p class="sr-only" role="status" aria-atomic="true">
      {{
        status === 'loading'
          ? '正在加载示例数据…'
          : status === 'error'
            ? '示例数据加载失败，请重试。'
            : status === 'success'
              ? `示例数据加载完成，共 ${records.length} 条记录。`
              : ''
      }}
    </p>
    <div class="data-content" :aria-busy="status === 'loading'">
      <MotionSwap :swap-key="contentKey">
        <div v-if="status === 'idle' || status === 'loading'" class="loading-state">
          <p>正在加载示例数据…</p>
          <NSkeleton text :repeat="3" />
        </div>
        <NAlert v-else-if="status === 'error'" type="error" title="加载未完成" class="error-state">
          <p>{{ error }}</p>
          <NButton @click="demo.retry">重试</NButton>
        </NAlert>
        <div v-else-if="!records.length" class="empty-state">
          <NEmpty description="暂无示例数据" />
          <p class="muted">切换演示场景即可查看正常数据。</p>
          <NButton @click="demo.retry">查看正常数据</NButton>
        </div>
        <div
          v-else
          role="region"
          aria-label="示例记录，可横向滚动"
          tabindex="0"
          class="table-region"
        >
          <NDataTable
            :columns="columns"
            :data="records"
            :row-key="rowKey"
            :bordered="false"
            :style="{ minWidth: '600px' }"
          />
        </div>
      </MotionSwap>
    </div>
    <p class="data-note muted">本地模拟数据 · 示例时间按浏览器时区显示 · 无需连接后端</p>
  </section>
</template>

<style scoped>
.data-toolbar {
  display: flex;
  gap: 16px;
  align-items: center;
  flex-wrap: wrap;
  margin-bottom: 24px;
}
.data-toolbar > span {
  font-size: 14px;
  color: var(--color-text-muted);
}
.data-toolbar :deep(.n-radio-button) {
  min-height: 44px;
  display: inline-flex;
  align-items: center;
}
.data-toolbar > button {
  margin-left: auto;
}
.data-content {
  min-height: 220px;
}
.loading-state {
  padding: 24px 0;
}
.loading-state p {
  margin-bottom: 16px;
  color: var(--color-text-muted);
}
.table-region {
  overflow: auto;
  border: 1px solid var(--color-divider);
  border-radius: var(--radius-card, 8px);
}
.empty-state {
  display: grid;
  gap: 16px;
  justify-items: center;
  padding: 24px;
  text-align: center;
}
.empty-state p,
.data-note {
  font-size: 12px;
}
.data-note {
  margin-top: 16px;
}
.error-state p {
  margin-bottom: 16px;
}
@media (max-width: 767px) {
  .data-toolbar {
    gap: 12px;
  }
  .data-toolbar > button {
    margin-left: 0;
  }
}
</style>
