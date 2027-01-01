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
import RoleForm from '@/components/roles/RoleForm.vue'
import AppIcon from '@/components/AppIcon.vue'
import { useDelayedLoading } from '@/composables/useDelayedLoading'
import { useOperationMessage } from '@/composables/useOperationMessage'
import { useRoles } from '@/composables/useRoles'
import type { Role, RoleScope, RoleStatus } from '@/types/role'

const props = withDefaults(defineProps<{ scope?: RoleScope }>(), { scope: 'platform' })
const roles = useRoles({ scope: props.scope })
const {
  query,
  items,
  pagination,
  loading,
  error,
  success,
  saving,
  mutationError,
  codeConflict,
  editorOpen,
  editingId,
  editingRole,
  detailLoading,
  detailError,
  permissions,
  permissionsLoading,
  permissionsError,
  boundPermissions,
  boundPermissionsLoading,
  boundPermissionsError,
  permissionProgress,
  statusTarget,
  deleteTarget,
} = roles
const message = useOperationMessage(success)
const showLoading = useDelayedLoading(loading)
const refreshList = async () => {
  if (loading.value) return
  if (await roles.load()) message.success('角色列表已刷新。')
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
const columns: DataTableColumns<Role> = [
  {
    title: '角色名称',
    key: 'name',
    width: 160,
    render: (row) => h('span', { class: 'role-name' }, row.name),
  },
  { title: '角色编码', key: 'code', width: 150, render: (row) => h('code', row.code) },
  {
    title: '描述',
    key: 'description',
    width: 220,
    render: (row) => h('span', { class: row.description ? '' : 'muted' }, row.description || '—'),
  },
  { title: '角色 ID', key: 'id', width: 180, render: (row) => h('code', row.id) },
  {
    title: '类型',
    key: 'is_system',
    width: 80,
    render: (row) => (row.is_system ? '系统角色' : '普通角色'),
  },
  {
    title: '状态',
    key: 'status',
    width: 80,
    render: (row) =>
      h(
        'span',
        { class: ['role-status', { 'is-active': row.status === 'active' }] },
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
    width: 180,
    render: (row) => {
      if (row.is_system)
        return h(
          'span',
          {
            class: 'muted role-protected',
            title: '系统角色由可信初始化维护，不可编辑、启停或删除',
          },
          '系统角色受保护',
        )
      return h('div', { class: 'button-row' }, [
        h(
          NButton,
          {
            size: 'tiny',
            text: true,
            type: 'primary',
            disabled: saving.value,
            'aria-label': `编辑 ${row.code}`,
            onClick: () => roles.openEditor(row),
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
            'aria-label': `${row.status === 'active' ? '停用' : '启用'} ${row.code}`,
            onClick: () => roles.openStatus(row),
          },
          { default: () => (row.status === 'active' ? '停用' : '启用') },
        ),
        h(
          NButton,
          {
            size: 'tiny',
            text: true,
            type: 'error',
            disabled: saving.value,
            'aria-label': `删除 ${row.code}`,
            onClick: () => roles.openDelete(row),
          },
          { default: () => '删除' },
        ),
      ])
    },
  },
]
const rowKey = (row: Role) => row.id
const statusAction = computed(() => (statusTarget.value?.status === 'active' ? '停用' : '启用'))
const statusTargetLabel = computed(() => {
  const role = statusTarget.value
  return role ? `${role.name}（${role.code}）` : ''
})
const statusDescription = computed(() =>
  statusTarget.value?.status === 'active'
    ? props.scope === 'tenant'
      ? '停用后，该角色的权限立即不再生效，已分配该角色的成员在重新启用前不会获得其授权。可随时重新启用。'
      : '停用后，该角色的权限立即不再生效，已分配的主体在重新启用前不会获得其授权。可随时重新启用。'
    : props.scope === 'tenant'
      ? '启用后，该角色重新对其已分配的成员生效，并按其现有权限授予恢复授权。'
      : '启用后，该角色重新对其已分配的主体生效，并按其现有权限授予恢复授权。',
)
const deleteDescription = computed(() =>
  props.scope === 'tenant'
    ? '删除后不可恢复，角色已授予的权限关系会同时移除；仍被当前租户成员分配的角色无法删除。'
    : '删除后不可恢复，角色已授予的权限关系会同时移除；仍被成员或平台用户分配的角色无法删除。',
)
const deleteTargetLabel = computed(() => {
  const role = deleteTarget.value
  return role ? `${role.name}（${role.code}）` : ''
})
const setStatus = (value: string | number) =>
  roles.setStatus(value === 'all' ? undefined : (value as RoleStatus))
</script>

<template>
  <div class="roles-page">
    <h1 class="sr-only">角色管理</h1>
    <section class="panel role-filter-card" aria-labelledby="roles-filter-title">
      <h2 id="roles-filter-title" class="sr-only">筛选条件</h2>
      <div class="role-toolbar">
        <div class="filter-field">
          <span id="role-status-label">状态</span>
          <NRadioGroup
            :value="query.status ?? 'all'"
            name="role-status"
            role="radiogroup"
            aria-labelledby="role-status-label"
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
    <section class="panel role-list-card" aria-labelledby="roles-list-title">
      <div class="panel-header">
        <h2 id="roles-list-title">角色列表</h2>
        <div class="button-row role-list-actions">
          <NButton type="primary" :disabled="saving" @click="roles.openEditor()">创建角色</NButton>
          <NButton :loading="showLoading" :disabled="loading || saving" @click="refreshList">
            刷新列表
          </NButton>
        </div>
      </div>
      <div class="role-content" :aria-busy="loading">
        <NAlert
          v-if="error && items.length"
          type="error"
          title="角色列表加载失败"
          role="alert"
          class="role-error role-refresh-error"
        >
          <p>{{ error }}</p>
          <NButton @click="refreshList">重试</NButton>
        </NAlert>
        <div v-if="showLoading && !items.length" role="status" class="role-loading">
          <p>正在加载角色…</p>
          <NSkeleton text :repeat="4" />
        </div>
        <NAlert
          v-else-if="error && !items.length"
          type="error"
          title="角色列表加载失败"
          role="alert"
          class="role-error"
        >
          <p>{{ error }}</p>
          <NButton @click="refreshList">重试</NButton>
        </NAlert>
        <div v-else-if="!loading && !items.length" class="role-empty">
          <NEmpty :description="query.status ? '当前状态下暂无角色' : '暂无角色'" />
          <p class="muted">
            {{
              query.status
                ? '可切换状态查看其他角色。'
                : scope === 'tenant'
                  ? '创建第一个租户角色并绑定权限。'
                  : '创建第一个角色，开始管理角色信息。'
            }}
          </p>
        </div>
        <div
          v-else-if="items.length"
          role="region"
          aria-label="角色列表，可横向滚动"
          tabindex="0"
          class="role-table"
        >
          <NDataTable
            :columns="columns"
            :data="items"
            :row-key="rowKey"
            :bordered="false"
            :style="{ minWidth: '1210px' }"
          />
        </div>
      </div>
      <div v-if="pagination && (items.length || (!showLoading && !error))" class="role-pagination">
        <p class="muted">共 {{ pagination.total }} 个角色</p>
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
              'aria-controls': 'role-page-size-options',
            }"
            :menu-props="{
              id: 'role-page-size-options',
              role: 'listbox',
              'aria-label': '每页数量选项',
            }"
            :node-props="pageSizeNodeProps"
            class="page-size"
            @update:show="pageSizeOpen = $event"
            @update:value="roles.setPageSize"
          />
          <nav class="pagination-buttons" aria-label="角色列表分页">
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
    :title="editingId ? '编辑角色' : '创建角色'"
    role="dialog"
    aria-modal="true"
    :aria-label="editingId ? '编辑角色' : '创建角色'"
    class="role-modal"
    :style="{ width: 'min(640px, calc(100vw - 32px))' }"
    :mask-closable="!saving"
    :close-on-esc="!saving"
    :closable="false"
    :auto-focus="false"
    @update:show="roles.closeEditor"
  >
    <template #header-extra>
      <NButton
        quaternary
        circle
        aria-label="关闭弹窗"
        :disabled="saving"
        @click="roles.closeEditor"
      >
        <AppIcon name="close" />
      </NButton>
    </template>
    <div v-if="detailLoading" role="status">
      <p>正在加载角色详情…</p>
      <NSkeleton text :repeat="3" />
    </div>
    <NAlert v-else-if="detailError" type="error" title="详情加载失败" role="alert">
      <p>{{ detailError }}</p>
      <NButton @click="roles.loadDetail">重试详情</NButton>
    </NAlert>
    <RoleForm
      v-else-if="!editingId || editingRole"
      :key="editingId ?? 'new'"
      :scope="scope"
      :role="editingRole"
      :pending="saving"
      :error="mutationError"
      :code-conflict="codeConflict"
      :permissions="permissions"
      :permissions-loading="permissionsLoading"
      :permissions-error="permissionsError"
      :bound-permissions="boundPermissions"
      :bound-permissions-loading="boundPermissionsLoading"
      :bound-permissions-error="boundPermissionsError"
      :binding-progress="permissionProgress"
      @submit="roles.saveRole"
      @cancel="roles.closeEditor"
      @retry-permissions="roles.loadEditorPermissions"
    />
  </NModal>
  <NModal
    :show="Boolean(statusTarget)"
    preset="card"
    :title="`${statusAction}角色`"
    role="dialog"
    aria-modal="true"
    :aria-label="`${statusAction}角色`"
    class="role-modal"
    :style="{ width: 'min(480px, calc(100vw - 32px))' }"
    :mask-closable="!saving"
    :close-on-esc="!saving"
    :closable="false"
    :auto-focus="false"
    @update:show="roles.closeStatus"
  >
    <template #header-extra>
      <NButton
        quaternary
        circle
        aria-label="关闭弹窗"
        :disabled="saving"
        @click="roles.closeStatus"
      >
        <AppIcon name="close" />
      </NButton>
    </template>
    <p class="status-question">确认{{ statusAction }}角色「{{ statusTargetLabel }}」？</p>
    <p class="muted status-description">{{ statusDescription }}</p>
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
      <NButton :disabled="saving" @click="roles.closeStatus">取消</NButton>
      <NButton type="primary" :loading="saving" :disabled="saving" @click="roles.confirmStatus">
        确认{{ statusAction }}
      </NButton>
    </div>
  </NModal>
  <NModal
    :show="Boolean(deleteTarget)"
    preset="card"
    title="删除角色"
    role="dialog"
    aria-modal="true"
    aria-label="删除角色"
    class="role-modal"
    :style="{ width: 'min(480px, calc(100vw - 32px))' }"
    :mask-closable="!saving"
    :close-on-esc="!saving"
    :closable="false"
    :auto-focus="false"
    @update:show="roles.closeDelete"
  >
    <template #header-extra>
      <NButton
        quaternary
        circle
        aria-label="关闭弹窗"
        :disabled="saving"
        @click="roles.closeDelete"
      >
        <AppIcon name="close" />
      </NButton>
    </template>
    <p class="status-question">确认删除角色「{{ deleteTargetLabel }}」？</p>
    <p class="muted status-description">
      {{ deleteDescription }}
    </p>
    <NAlert v-if="mutationError" type="error" title="删除失败" role="alert" class="status-error">
      {{ mutationError }}
    </NAlert>
    <div class="button-row status-actions">
      <NButton :disabled="saving" @click="roles.closeDelete">取消</NButton>
      <NButton type="error" :loading="saving" :disabled="saving" @click="roles.confirmDelete">
        确认删除
      </NButton>
    </div>
  </NModal>
</template>

<style scoped>
.roles-page {
  display: flex;
  flex-direction: column;
  flex: 1;
  gap: var(--layout-gap, 12px);
  min-width: 0;
}
.role-list-card {
  display: flex;
  flex-direction: column;
  flex: 1;
}
.role-list-card .panel-header {
  align-items: center;
  gap: 8px;
  margin-bottom: 10px;
}
.role-toolbar {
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
.role-content {
  min-height: 0;
}
.role-loading {
  padding: 12px 0;
}
.role-loading p {
  margin-bottom: 12px;
  color: var(--color-text-muted);
}
.role-empty {
  display: grid;
  justify-items: center;
  gap: 8px;
  padding: 24px 12px;
  text-align: center;
}
.role-table {
  overflow: auto;
  border: 1px solid var(--color-divider);
  border-radius: var(--radius-card, 8px);
}
.role-table :deep(td) {
  overflow-wrap: anywhere;
}
.role-table :deep(.n-button) {
  min-height: var(--control-height-small);
}
.role-table :deep(.role-name) {
  font-weight: 600;
}
.role-table :deep(code) {
  font-size: 12px;
}
.role-table :deep(.role-protected) {
  font-size: 12px;
}
.role-table :deep(.role-status) {
  display: inline-block;
  padding: 2px 6px;
  font-size: 12px;
  border-radius: 4px;
  color: var(--color-text-muted);
  background: color-mix(in srgb, var(--color-text-muted) 8%, var(--color-surface));
}
.role-table :deep(.role-status.is-active) {
  color: var(--color-primary);
  background: color-mix(in srgb, var(--color-primary) 8%, var(--color-surface));
}
.role-pagination,
.pagination-controls,
.pagination-buttons {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.role-pagination {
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
.role-error,
.status-error {
  overflow-wrap: anywhere;
}
.role-refresh-error {
  margin-bottom: 10px;
}
.role-error p {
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
  .role-list-actions {
    flex-wrap: nowrap;
  }
  .role-pagination {
    align-items: flex-start;
  }
}
</style>
