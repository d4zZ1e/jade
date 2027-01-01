<script setup lang="ts">
import { computed, h, ref } from 'vue'
import {
  NAlert,
  NButton,
  NDataTable,
  NEmpty,
  NModal,
  NRadioButton,
  NRadioGroup,
  NSelect,
  NSkeleton,
} from 'naive-ui'
import type { DataTableColumns, SelectProps } from 'naive-ui'
import UserForm from '@/components/users/UserForm.vue'
import AppIcon from '@/components/AppIcon.vue'
import { useDelayedLoading } from '@/composables/useDelayedLoading'
import { useOperationMessage } from '@/composables/useOperationMessage'
import { useUsers } from '@/composables/useUsers'
import type { User, UserStatus } from '@/types/user'

const users = useUsers()
const {
  query,
  items,
  pagination,
  loading,
  error,
  success,
  saving,
  mutationError,
  usernameConflict,
  emailConflict,
  editorOpen,
  editingId,
  editingUser,
  detailLoading,
  detailError,
  statusTarget,
} = users
const message = useOperationMessage(success)
const showLoading = useDelayedLoading(loading)
const refreshList = async () => {
  if (loading.value) return
  if (await users.load()) message.success('用户列表已刷新。')
}
const pageSizeOptions = [10, 20, 50, 100].map((size) => ({ label: `${size} 条 / 页`, value: size }))
const pageSizeOpen = ref(false)
const pageSizeNodeProps: NonNullable<SelectProps['nodeProps']> = (option) => ({
  role: 'option',
  'aria-selected': 'value' in option && option.value === query.page_size,
})
const formatter = new Intl.DateTimeFormat('zh-CN', {
  year: 'numeric',
  month: '2-digit',
  day: '2-digit',
  hour: '2-digit',
  minute: '2-digit',
  hour12: false,
})
const columns: DataTableColumns<User> = [
  {
    title: '用户名',
    key: 'username',
    width: 160,
    render: (row) => h('span', { class: 'user-name' }, row.username),
  },
  {
    title: '显示名称',
    key: 'display_name',
    width: 140,
    render: (row) => h('span', { class: row.display_name ? '' : 'muted' }, row.display_name || '—'),
  },
  { title: '邮箱', key: 'email', width: 220 },
  { title: '用户 ID', key: 'id', width: 180, render: (row) => h('code', row.id) },
  {
    title: '状态',
    key: 'status',
    width: 80,
    render: (row) =>
      h(
        'span',
        { class: ['user-status', { 'is-active': row.status === 'active' }] },
        row.status === 'active' ? '已启用' : '已停用',
      ),
  },
  {
    title: () => h('span', { title: '时间按浏览器所在时区显示' }, '创建时间'),
    key: 'created_at',
    width: 160,
    render: (row) => formatter.format(new Date(row.created_at)),
  },
  {
    title: '操作',
    key: 'actions',
    width: 132,
    render: (row) =>
      h('div', { class: 'button-row' }, [
        h(
          NButton,
          {
            size: 'tiny',
            text: true,
            type: 'primary',
            disabled: saving.value,
            'aria-label': `编辑 ${row.username}`,
            onClick: () => users.openEditor(row),
          },
          { default: () => '编辑' },
        ),
        h(
          NButton,
          {
            size: 'tiny',
            text: true,
            type: 'primary',
            disabled: saving.value,
            'aria-label': `${row.status === 'active' ? '停用' : '启用'} ${row.username}`,
            onClick: () => users.openStatus(row),
          },
          { default: () => (row.status === 'active' ? '停用' : '启用') },
        ),
      ]),
  },
]
const rowKey = (row: User) => row.id
const statusAction = computed(() => (statusTarget.value?.status === 'active' ? '停用' : '启用'))
const statusTargetLabel = computed(() => {
  const user = statusTarget.value
  if (!user) return ''
  return user.display_name ? `${user.display_name}（${user.username}）` : user.username
})
const setStatus = (value: string | number) =>
  users.setStatus(value === 'all' ? undefined : (value as UserStatus))
</script>

<template>
  <div class="users-page">
    <h1 class="sr-only">用户管理</h1>
    <section class="panel user-filter-card" aria-labelledby="users-filter-title">
      <h2 id="users-filter-title" class="sr-only">筛选条件</h2>
      <div class="user-toolbar">
        <div class="filter-field">
          <span id="user-status-label">状态</span>
          <NRadioGroup
            :value="query.status ?? 'all'"
            name="user-status"
            role="radiogroup"
            aria-labelledby="user-status-label"
            :disabled="saving"
            @update:value="setStatus"
          >
            <NRadioButton value="all">全部</NRadioButton>
            <NRadioButton value="active">已启用</NRadioButton>
            <NRadioButton value="disabled">已停用</NRadioButton>
          </NRadioGroup>
        </div>
      </div>
    </section>
    <section class="panel user-list-card" aria-labelledby="users-list-title">
      <div class="panel-header">
        <h2 id="users-list-title">用户列表</h2>
        <div class="button-row user-list-actions">
          <NButton type="primary" :disabled="saving" @click="users.openEditor()">创建用户</NButton>
          <NButton :loading="showLoading" :disabled="loading || saving" @click="refreshList">
            刷新列表
          </NButton>
        </div>
      </div>
      <div class="user-content" :aria-busy="loading">
        <NAlert
          v-if="error && items.length"
          type="error"
          title="用户列表加载失败"
          role="alert"
          class="user-error user-refresh-error"
        >
          <p>{{ error }}</p>
          <NButton @click="refreshList">重试</NButton>
        </NAlert>
        <div v-if="showLoading && !items.length" role="status" class="user-loading">
          <p>正在加载用户…</p>
          <NSkeleton text :repeat="4" />
        </div>
        <NAlert
          v-else-if="error && !items.length"
          type="error"
          title="用户列表加载失败"
          role="alert"
          class="user-error"
        >
          <p>{{ error }}</p>
          <NButton @click="refreshList">重试</NButton>
        </NAlert>
        <div v-else-if="!loading && !items.length" class="user-empty">
          <NEmpty :description="query.status ? '当前状态下暂无用户' : '暂无用户'" />
          <p class="muted">
            {{ query.status ? '可切换状态查看其他用户。' : '创建第一个用户，开始管理用户信息。' }}
          </p>
        </div>
        <div
          v-else-if="items.length"
          role="region"
          aria-label="用户列表，可横向滚动"
          tabindex="0"
          class="user-table"
        >
          <NDataTable
            :columns="columns"
            :data="items"
            :row-key="rowKey"
            :bordered="false"
            :style="{ minWidth: '1072px' }"
          />
        </div>
      </div>
      <div v-if="pagination && (items.length || (!showLoading && !error))" class="user-pagination">
        <p class="muted">共 {{ pagination.total }} 个用户</p>
        <div class="pagination-controls">
          <NSelect
            :value="query.page_size"
            :options="pageSizeOptions"
            :disabled="saving"
            filterable
            :input-props="{
              role: 'combobox',
              'aria-label': '每页数量',
              'aria-expanded': pageSizeOpen,
              'aria-controls': 'user-page-size-options',
            }"
            :menu-props="{
              id: 'user-page-size-options',
              role: 'listbox',
              'aria-label': '每页数量选项',
            }"
            :node-props="pageSizeNodeProps"
            class="page-size"
            @update:show="pageSizeOpen = $event"
            @update:value="users.setPageSize"
          />
          <nav class="pagination-buttons" aria-label="用户列表分页">
            <NButton :disabled="saving || query.page <= 1" @click="query.page -= 1">上一页</NButton>
            <span aria-live="polite">
              {{ query.page }} / {{ Math.max(1, pagination.total_pages) }}
            </span>
            <NButton :disabled="saving || !pagination.has_next" @click="query.page += 1">
              下一页
            </NButton>
          </nav>
        </div>
      </div>
    </section>
  </div>

  <NModal
    :show="editorOpen"
    preset="card"
    :title="editingId ? '编辑用户' : '创建用户'"
    role="dialog"
    aria-modal="true"
    :aria-label="editingId ? '编辑用户' : '创建用户'"
    class="user-modal"
    :style="{ width: 'min(520px, calc(100vw - 32px))' }"
    :mask-closable="!saving"
    :close-on-esc="!saving"
    :closable="false"
    :auto-focus="false"
    @update:show="users.closeEditor"
  >
    <template #header-extra>
      <NButton
        quaternary
        circle
        aria-label="关闭弹窗"
        :disabled="saving"
        @click="users.closeEditor"
      >
        <AppIcon name="close" />
      </NButton>
    </template>
    <div v-if="detailLoading" role="status">
      <p>正在加载用户详情…</p>
      <NSkeleton text :repeat="3" />
    </div>
    <NAlert v-else-if="detailError" type="error" title="详情加载失败" role="alert">
      <p>{{ detailError }}</p>
      <NButton @click="users.loadDetail">重试详情</NButton>
    </NAlert>
    <UserForm
      v-else-if="!editingId || editingUser"
      :key="editingId ?? 'new'"
      :user="editingUser"
      :pending="saving"
      :error="mutationError"
      :username-conflict="usernameConflict"
      :email-conflict="emailConflict"
      @submit="users.saveUser"
      @cancel="users.closeEditor"
    />
  </NModal>
  <NModal
    :show="Boolean(statusTarget)"
    preset="card"
    :title="`${statusAction}用户`"
    role="dialog"
    aria-modal="true"
    :aria-label="`${statusAction}用户`"
    class="user-modal"
    :style="{ width: 'min(480px, calc(100vw - 32px))' }"
    :mask-closable="!saving"
    :close-on-esc="!saving"
    :closable="false"
    :auto-focus="false"
    @update:show="users.closeStatus"
  >
    <template #header-extra>
      <NButton
        quaternary
        circle
        aria-label="关闭弹窗"
        :disabled="saving"
        @click="users.closeStatus"
      >
        <AppIcon name="close" />
      </NButton>
    </template>
    <p class="status-question">确认{{ statusAction }}用户「{{ statusTargetLabel }}」？</p>
    <p class="muted status-description">
      {{
        statusTarget?.status === 'active'
          ? '停用后，该用户将无法登录或访问受保护资源。可随时重新启用。'
          : '启用后，该用户可按已有成员关系与权限配置恢复访问。'
      }}
    </p>
    <NAlert
      v-if="mutationError"
      type="error"
      title="状态更新失败"
      role="alert"
      class="status-error"
    >
      {{ mutationError }}
    </NAlert>
    <div class="button-row status-actions">
      <NButton :disabled="saving" @click="users.closeStatus">取消</NButton>
      <NButton type="primary" :loading="saving" :disabled="saving" @click="users.confirmStatus">
        确认{{ statusAction }}
      </NButton>
    </div>
  </NModal>
</template>

<style scoped>
.users-page {
  display: flex;
  flex-direction: column;
  flex: 1;
  gap: var(--layout-gap, 12px);
  min-width: 0;
}
.user-list-card {
  display: flex;
  flex-direction: column;
  flex: 1;
}
.user-list-card .panel-header {
  align-items: center;
  gap: 8px;
  margin-bottom: 10px;
}
.user-toolbar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px 20px;
}
.filter-field {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}
.filter-field > :is(span, label) {
  font-size: 13px;
  white-space: nowrap;
  color: var(--color-text-muted);
}
.filter-field :deep(.n-radio-button) {
  min-height: var(--control-height);
  display: inline-flex;
  align-items: center;
}
.user-content {
  min-height: 0;
}
.user-loading {
  padding: 12px 0;
}
.user-loading p {
  margin-bottom: 12px;
  color: var(--color-text-muted);
}
.user-empty {
  display: grid;
  justify-items: center;
  gap: 8px;
  padding: 24px 12px;
  text-align: center;
}
.user-table {
  overflow: auto;
  border: 1px solid var(--color-divider);
  border-radius: var(--radius-card, 8px);
}
.user-table :deep(td) {
  overflow-wrap: anywhere;
}
.user-table :deep(.n-button) {
  min-height: var(--control-height-small);
}
.user-table :deep(.user-name) {
  font-weight: 600;
}
.user-table :deep(code) {
  font-size: 12px;
}
.user-table :deep(.user-status) {
  display: inline-block;
  padding: 2px 6px;
  font-size: 12px;
  border-radius: 4px;
  color: var(--color-text-muted);
  background: color-mix(in srgb, var(--color-text-muted) 8%, var(--color-surface));
}
.user-table :deep(.user-status.is-active) {
  color: var(--color-primary);
  background: color-mix(in srgb, var(--color-primary) 8%, var(--color-surface));
}
.user-pagination,
.pagination-controls,
.pagination-buttons {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.user-pagination {
  justify-content: space-between;
  margin-top: 12px;
  font-size: 12px;
}
.pagination-controls {
  gap: 12px;
}
.pagination-buttons {
  gap: 8px;
}
.pagination-buttons :deep(.n-button) {
  min-height: var(--control-height-small);
}
.page-size {
  width: 116px;
}
.user-error,
.status-error {
  overflow-wrap: anywhere;
}
.user-refresh-error {
  margin-bottom: 10px;
}
.user-error p {
  margin-bottom: 12px;
}
.status-question {
  overflow-wrap: anywhere;
}
.status-description {
  margin-top: 12px;
  font-size: 14px;
}
.status-error {
  margin-top: 16px;
}
.status-actions {
  justify-content: flex-end;
  margin-top: 16px;
}
@media (max-width: 767px) {
  .user-list-actions {
    flex-wrap: nowrap;
  }
  .user-pagination {
    align-items: flex-start;
  }
}
</style>
