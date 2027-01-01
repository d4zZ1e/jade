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
import MemberForm from '@/components/members/MemberForm.vue'
import MemberRolesModal from '@/components/members/MemberRolesModal.vue'
import AppIcon from '@/components/AppIcon.vue'
import { useDelayedLoading } from '@/composables/useDelayedLoading'
import { useOperationMessage } from '@/composables/useOperationMessage'
import { useMembers } from '@/composables/useMembers'
import type { MemberActionKind } from '@/composables/useMembers'
import { useAuthStore } from '@/stores/auth'
import type { Member, MemberStatus } from '@/types/member'

const members = useMembers()
const auth = useAuthStore()
const {
  query,
  items,
  pagination,
  loading,
  error,
  success,
  saving,
  mutationError,
  duplicateMember,
  userNotFound,
  editorOpen,
  action,
} = members
const message = useOperationMessage(success)
const showLoading = useDelayedLoading(loading)
const refreshList = async () => {
  if (loading.value) return
  if (await members.load()) message.success('成员列表已刷新。')
}
const statusLabels: Record<MemberStatus, string> = {
  active: '已启用',
  disabled: '已停用',
  removed: '已移除',
}
const actionLabels: Record<MemberActionKind, string> = {
  disable: '停用',
  enable: '启用',
  remove: '移除',
  restore: '恢复',
}
const pageSizeOptions = [10, 20, 50, 100].map((size) => ({ label: `${size} 条 / 页`, value: size }))
const pageSizeOpen = ref(false)
const roleTarget = ref<Member | null>(null)
const canReadRoles = computed(
  () => auth.permissions === null || auth.permissions.has('iam:role:read'),
)
const canAssignRoles = computed(
  () => auth.permissions === null || auth.permissions.has('iam:role:assign'),
)
const openRoles = (member: Member) => {
  if (saving.value || !canReadRoles.value) return
  roleTarget.value = member
}
const closeRoles = () => {
  roleTarget.value = null
}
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
const columns: DataTableColumns<Member> = [
  {
    title: '用户 ID',
    key: 'user_id',
    width: 180,
    render: (row) => h('code', { class: 'member-user-id' }, row.user_id),
  },
  { title: '成员 ID', key: 'id', width: 180, render: (row) => h('code', row.id) },
  {
    title: '状态',
    key: 'status',
    width: 88,
    render: (row) =>
      h('span', { class: ['member-status', `is-${row.status}`] }, statusLabels[row.status]),
  },
  {
    title: () => h('span', { title: '时间按浏览器所在时区显示' }, '创建时间'),
    key: 'created_at',
    width: 160,
    render: (row) => formatter.format(new Date(row.created_at)),
  },
  {
    title: () => h('span', { title: '时间按浏览器所在时区显示' }, '更新时间'),
    key: 'updated_at',
    width: 160,
    render: (row) => formatter.format(new Date(row.updated_at)),
  },
  {
    title: '操作',
    key: 'actions',
    width: 216,
    render: (row) => {
      const roleButton = canReadRoles.value
        ? h(
            NButton,
            {
              size: 'tiny',
              text: true,
              type: 'primary',
              disabled: saving.value,
              'aria-label': `编辑成员 ${row.user_id}`,
              onClick: () => openRoles(row),
            },
            { default: () => '编辑' },
          )
        : null
      if (row.status === 'removed') {
        return h('div', { class: 'button-row' }, [
          ...(roleButton ? [roleButton] : []),
          h(
            NButton,
            {
              size: 'tiny',
              text: true,
              type: 'primary',
              disabled: saving.value,
              'aria-label': `恢复成员 ${row.user_id}`,
              onClick: () => members.openRestore(row),
            },
            { default: () => '恢复' },
          ),
        ])
      }
      const toggleLabel = row.status === 'active' ? '停用' : '启用'
      return h('div', { class: 'button-row' }, [
        ...(roleButton ? [roleButton] : []),
        h(
          NButton,
          {
            size: 'tiny',
            text: true,
            type: 'primary',
            disabled: saving.value,
            'aria-label': `${toggleLabel}成员 ${row.user_id}`,
            onClick: () => members.openStatus(row),
          },
          { default: () => toggleLabel },
        ),
        h(
          NButton,
          {
            size: 'tiny',
            text: true,
            type: 'error',
            disabled: saving.value,
            'aria-label': `移除成员 ${row.user_id}`,
            onClick: () => members.openRemove(row),
          },
          { default: () => '移除' },
        ),
      ])
    },
  },
]
const rowKey = (row: Member) => row.id
const actionLabel = computed(() => (action.value ? actionLabels[action.value.kind] : ''))
const actionTitle = computed(() => `${actionLabel.value}成员`)
const actionTargetLabel = computed(() =>
  action.value ? `用户 ${action.value.member.user_id}（成员 ID：${action.value.member.id}）` : '',
)
const actionDescription = computed(() => {
  switch (action.value?.kind) {
    case 'disable':
      return '停用后，该成员将无法访问当前租户。可随时重新启用。'
    case 'enable':
      return '启用后，该成员将恢复当前租户访问能力，权限仍由已分配角色决定。'
    case 'remove':
      return '移除后，该成员将无法访问当前租户，但成员记录与角色关系保留。可在“已移除”筛选中恢复。'
    case 'restore':
      return '恢复后，该成员将重新变为启用状态，沿用原成员 ID 与创建时间。'
  }
  return ''
})
const actionConfirmType = computed(() => (action.value?.kind === 'remove' ? 'error' : 'primary'))
const setStatus = (value: string | number) =>
  members.setStatus(value === 'all' ? undefined : (value as MemberStatus))
</script>

<template>
  <div class="members-page">
    <h1 class="sr-only">成员管理</h1>
    <section class="panel member-filter-card" aria-labelledby="members-filter-title">
      <h2 id="members-filter-title" class="sr-only">筛选条件</h2>
      <div class="member-toolbar">
        <div class="filter-field">
          <span id="member-status-label">状态</span>
          <NRadioGroup
            :value="query.status ?? 'all'"
            name="member-status"
            role="radiogroup"
            aria-labelledby="member-status-label"
            :disabled="saving"
            @update:value="setStatus"
          >
            <NRadioButton value="all">全部</NRadioButton>
            <NRadioButton value="active">已启用</NRadioButton>
            <NRadioButton value="disabled">已停用</NRadioButton>
            <NRadioButton value="removed">已移除</NRadioButton>
          </NRadioGroup>
        </div>
      </div>
    </section>
    <section class="panel member-list-card" aria-labelledby="members-list-title">
      <div class="panel-header">
        <h2 id="members-list-title">成员列表</h2>
        <div class="button-row member-list-actions">
          <NButton type="primary" :disabled="saving" @click="members.openEditor()">
            添加成员
          </NButton>
          <NButton :loading="showLoading" :disabled="loading || saving" @click="refreshList">
            刷新列表
          </NButton>
        </div>
      </div>
      <div class="member-content" :aria-busy="loading">
        <NAlert
          v-if="error && items.length"
          type="error"
          title="成员列表加载失败"
          role="alert"
          class="member-error member-refresh-error"
        >
          <p>{{ error }}</p>
          <NButton @click="refreshList">重试</NButton>
        </NAlert>
        <div v-if="showLoading && !items.length" role="status" class="member-loading">
          <p>正在加载成员…</p>
          <NSkeleton text :repeat="4" />
        </div>
        <NAlert
          v-else-if="error && !items.length"
          type="error"
          title="成员列表加载失败"
          role="alert"
          class="member-error"
        >
          <p>{{ error }}</p>
          <NButton @click="refreshList">重试</NButton>
        </NAlert>
        <div v-else-if="!loading && !items.length" class="member-empty">
          <NEmpty :description="query.status ? '当前状态下暂无成员' : '暂无成员'" />
          <p class="muted">
            {{
              query.status ? '可切换状态查看其他成员。' : '添加第一个成员，开始管理当前租户成员。'
            }}
          </p>
        </div>
        <div
          v-else-if="items.length"
          role="region"
          aria-label="成员列表，可横向滚动"
          tabindex="0"
          class="member-table"
        >
          <NDataTable
            :columns="columns"
            :data="items"
            :row-key="rowKey"
            :bordered="false"
            :style="{ minWidth: '984px' }"
          />
        </div>
      </div>
      <div
        v-if="pagination && (items.length || (!showLoading && !error))"
        class="member-pagination"
      >
        <p class="muted">共 {{ pagination.total }} 个成员</p>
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
              'aria-controls': 'member-page-size-options',
            }"
            :menu-props="{
              id: 'member-page-size-options',
              role: 'listbox',
              'aria-label': '每页数量选项',
            }"
            :node-props="pageSizeNodeProps"
            class="page-size"
            @update:show="pageSizeOpen = $event"
            @update:value="members.setPageSize"
          />
          <nav class="pagination-buttons" aria-label="成员列表分页">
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
    title="添加成员"
    role="dialog"
    aria-modal="true"
    aria-label="添加成员"
    class="member-modal"
    :style="{ width: 'min(520px, calc(100vw - 32px))' }"
    :mask-closable="!saving"
    :close-on-esc="!saving"
    :closable="false"
    :auto-focus="false"
    @update:show="members.closeEditor"
  >
    <template #header-extra>
      <NButton
        quaternary
        circle
        aria-label="关闭弹窗"
        :disabled="saving"
        @click="members.closeEditor"
      >
        <AppIcon name="close" />
      </NButton>
    </template>
    <MemberForm
      :pending="saving"
      :error="mutationError"
      :duplicate-member="duplicateMember"
      :user-not-found="userNotFound"
      @submit="members.saveMember"
      @cancel="members.closeEditor"
    />
  </NModal>
  <NModal
    :show="Boolean(action)"
    preset="card"
    :title="actionTitle"
    role="dialog"
    aria-modal="true"
    :aria-label="actionTitle"
    class="member-modal"
    :style="{ width: 'min(480px, calc(100vw - 32px))' }"
    :mask-closable="!saving"
    :close-on-esc="!saving"
    :closable="false"
    :auto-focus="false"
    @update:show="members.closeAction"
  >
    <template #header-extra>
      <NButton
        quaternary
        circle
        aria-label="关闭弹窗"
        :disabled="saving"
        @click="members.closeAction"
      >
        <AppIcon name="close" />
      </NButton>
    </template>
    <p class="status-question">确认{{ actionLabel }}成员「{{ actionTargetLabel }}」？</p>
    <p class="muted status-description">{{ actionDescription }}</p>
    <NAlert
      v-if="mutationError"
      type="error"
      :title="`${actionLabel}成员失败`"
      role="alert"
      class="status-error"
    >
      {{ mutationError }}
    </NAlert>
    <div class="button-row status-actions">
      <NButton :disabled="saving" @click="members.closeAction">取消</NButton>
      <NButton
        :type="actionConfirmType"
        :loading="saving"
        :disabled="saving"
        @click="members.confirmAction"
      >
        确认{{ actionLabel }}
      </NButton>
    </div>
  </NModal>
  <MemberRolesModal :member="roleTarget" :can-assign-roles="canAssignRoles" @close="closeRoles" />
</template>

<style scoped>
.members-page {
  display: flex;
  flex-direction: column;
  flex: 1;
  gap: var(--layout-gap, 12px);
  min-width: 0;
}
.member-list-card {
  display: flex;
  flex-direction: column;
  flex: 1;
}
.member-list-card .panel-header {
  align-items: center;
  gap: 8px;
  margin-bottom: 10px;
}
.member-toolbar {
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
.member-content {
  min-height: 0;
}
.member-loading {
  padding: 12px 0;
}
.member-loading p {
  margin-bottom: 12px;
  color: var(--color-text-muted);
}
.member-empty {
  display: grid;
  justify-items: center;
  gap: 8px;
  padding: 24px 12px;
  text-align: center;
}
.member-table {
  overflow: auto;
  border: 1px solid var(--color-divider);
  border-radius: var(--radius-card, 8px);
}
.member-table :deep(td) {
  overflow-wrap: anywhere;
}
.member-table :deep(.n-button) {
  min-height: var(--control-height-small);
}
.member-table :deep(.member-user-id) {
  font-weight: 600;
}
.member-table :deep(code) {
  font-size: 12px;
}
.member-table :deep(.member-status) {
  display: inline-block;
  padding: 2px 6px;
  font-size: 12px;
  border-radius: 4px;
  color: var(--color-text-muted);
  background: color-mix(in srgb, var(--color-text-muted) 8%, var(--color-surface));
}
.member-table :deep(.member-status.is-active) {
  color: var(--color-primary);
  background: color-mix(in srgb, var(--color-primary) 8%, var(--color-surface));
}
.member-table :deep(.member-status.is-removed) {
  color: var(--color-danger);
  background: color-mix(in srgb, var(--color-danger) 8%, var(--color-surface));
}
.member-pagination,
.pagination-controls,
.pagination-buttons {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.member-pagination {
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
.member-error,
.status-error {
  overflow-wrap: anywhere;
}
.member-refresh-error {
  margin-bottom: 10px;
}
.member-error p {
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
  .member-list-actions {
    flex-wrap: nowrap;
  }
  .member-pagination {
    align-items: flex-start;
  }
}
</style>
