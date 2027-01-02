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
import { formatDateTime, t } from '@/i18n'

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
  if (await roles.load()) message.success(t('roles.refreshed'))
}
const pageSizeOptions = computed(() =>
  [10, 20, 50, 100].map((size) => ({ label: t('common.perPage', { size }), value: size })),
)
const pageSizeOpen = ref(false)
const pageSizeNodeProps: NonNullable<SelectProps['nodeProps']> = (option) => ({
  role: 'option',
  'aria-selected': 'value' in option && option.value === query.page_size,
})
const columns = computed<DataTableColumns<Role>>(() => [
  {
    title: t('common.roleName'),
    key: 'name',
    width: 160,
    render: (row) => h('span', { class: 'role-name' }, row.name),
  },
  {
    title: t('common.roleCode'),
    key: 'code',
    width: 150,
    render: (row) => h('code', row.code),
  },
  {
    title: t('common.description'),
    key: 'description',
    width: 220,
    render: (row) => h('span', { class: row.description ? '' : 'muted' }, row.description || '—'),
  },
  { title: t('common.roleId'), key: 'id', width: 180, render: (row) => h('code', row.id) },
  {
    title: t('common.type'),
    key: 'is_system',
    width: 80,
    render: (row) => (row.is_system ? t('common.systemRole') : t('common.customRole')),
  },
  {
    title: t('common.status'),
    key: 'status',
    width: 80,
    render: (row) =>
      h(
        'span',
        { class: ['role-status', { 'is-active': row.status === 'active' }] },
        row.status === 'active' ? t('common.active') : t('common.disabled'),
      ),
  },
  {
    title: () => h('span', { title: t('common.timezoneHint') }, t('common.createdAt')),
    key: 'created_at',
    width: 160,
    render: (row) => formatDateTime(row.created_at),
  },
  {
    title: t('common.actions'),
    key: 'actions',
    width: 180,
    render: (row) => {
      if (row.is_system)
        return h(
          'span',
          {
            class: 'muted role-protected',
            title: t('common.systemRoleProtectedHint'),
          },
          t('common.systemRoleProtected'),
        )
      return h('div', { class: 'button-row' }, [
        h(
          NButton,
          {
            size: 'tiny',
            text: true,
            type: 'primary',
            disabled: saving.value,
            'aria-label': t('common.editAria', { name: row.code }),
            onClick: () => roles.openEditor(row),
          },
          { default: () => t('common.edit') },
        ),
        h(
          NButton,
          {
            size: 'tiny',
            text: true,
            type: 'primary',
            disabled: saving.value,
            'aria-label': t('common.actionOnAria', {
              action: row.status === 'active' ? t('common.disable') : t('common.enable'),
              name: row.code,
            }),
            onClick: () => roles.openStatus(row),
          },
          {
            default: () => (row.status === 'active' ? t('common.disable') : t('common.enable')),
          },
        ),
        h(
          NButton,
          {
            size: 'tiny',
            text: true,
            type: 'error',
            disabled: saving.value,
            'aria-label': t('common.deleteAria', { name: row.code }),
            onClick: () => roles.openDelete(row),
          },
          { default: () => t('common.delete') },
        ),
      ])
    },
  },
])
const rowKey = (row: Role) => row.id
const statusAction = computed(() =>
  statusTarget.value?.status === 'active' ? t('common.disable') : t('common.enable'),
)
const statusTargetLabel = computed(() => {
  const role = statusTarget.value
  return role ? t('common.nameWithDetail', { name: role.name, detail: role.code }) : ''
})
const statusDescription = computed(() => {
  const isTenant = props.scope === 'tenant'
  if (statusTarget.value?.status === 'active') {
    return t(isTenant ? 'roles.disableDescriptionTenant' : 'roles.disableDescriptionPlatform')
  }
  return t(isTenant ? 'roles.enableDescriptionTenant' : 'roles.enableDescriptionPlatform')
})
const deleteDescription = computed(() =>
  t(props.scope === 'tenant' ? 'roles.deleteDescriptionTenant' : 'roles.deleteDescriptionPlatform'),
)
const deleteTargetLabel = computed(() => {
  const role = deleteTarget.value
  return role ? t('roles.deleteTarget', { name: role.name, code: role.code }) : ''
})
const setStatus = (value: string | number) =>
  roles.setStatus(value === 'all' ? undefined : (value as RoleStatus))
</script>

<template>
  <div class="roles-page">
    <h1 class="sr-only">{{ scope === 'tenant' ? t('nav.tenantRoles') : t('nav.roles') }}</h1>
    <section class="panel role-filter-card" aria-labelledby="roles-filter-title">
      <h2 id="roles-filter-title" class="sr-only">{{ t('common.filterConditions') }}</h2>
      <div class="role-toolbar">
        <div class="filter-field">
          <span id="role-status-label">{{ t('common.status') }}</span>
          <NRadioGroup
            :value="query.status ?? 'all'"
            name="role-status"
            role="radiogroup"
            aria-labelledby="role-status-label"
            :disabled="saving"
            @update:value="setStatus"
          >
            <NRadioButton value="all">{{ t('common.all') }}</NRadioButton>
            <NRadioButton value="active">{{ t('common.active') }}</NRadioButton>
            <NRadioButton value="disabled">{{ t('common.disabled') }}</NRadioButton>
          </NRadioGroup>
        </div>
      </div>
    </section>
    <section class="panel role-list-card" aria-labelledby="roles-list-title">
      <div class="panel-header">
        <h2 id="roles-list-title">{{ t('roles.listTitle') }}</h2>
        <div class="button-row role-list-actions">
          <NButton type="primary" :disabled="saving" @click="roles.openEditor()">
            {{ t('roles.create') }}
          </NButton>
          <NButton :loading="showLoading" :disabled="loading || saving" @click="refreshList">
            {{ t('common.refreshList') }}
          </NButton>
        </div>
      </div>
      <div class="role-content" :aria-busy="loading">
        <NAlert
          v-if="error && items.length"
          type="error"
          :title="t('roles.loadFailed')"
          role="alert"
          class="role-error role-refresh-error"
        >
          <p>{{ error }}</p>
          <NButton @click="refreshList">{{ t('common.retry') }}</NButton>
        </NAlert>
        <div v-if="showLoading && !items.length" role="status" class="role-loading">
          <p>{{ t('roles.loading') }}</p>
          <NSkeleton text :repeat="4" />
        </div>
        <NAlert
          v-else-if="error && !items.length"
          type="error"
          :title="t('roles.loadFailed')"
          role="alert"
          class="role-error"
        >
          <p>{{ error }}</p>
          <NButton @click="refreshList">{{ t('common.retry') }}</NButton>
        </NAlert>
        <div v-else-if="!loading && !items.length" class="role-empty">
          <NEmpty :description="query.status ? t('roles.emptyFiltered') : t('roles.empty')" />
          <p class="muted">
            {{
              query.status
                ? t('roles.emptyFilteredHint')
                : scope === 'tenant'
                  ? t('roles.emptyTenantHint')
                  : t('roles.emptyHint')
            }}
          </p>
        </div>
        <div
          v-else-if="items.length"
          role="region"
          :aria-label="t('roles.tableAria')"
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
        <p class="muted">{{ t('roles.total', { count: pagination.total }) }}</p>
        <div class="pagination-controls">
          <NSelect
            :value="query.page_size"
            :options="pageSizeOptions"
            :disabled="saving"
            filterable
            :input-props="{
              role: 'combobox',
              'aria-label': t('common.pageSize'),
              'aria-expanded': pageSizeOpen,
              'aria-controls': 'role-page-size-options',
            }"
            :menu-props="{
              id: 'role-page-size-options',
              role: 'listbox',
              'aria-label': t('common.pageSizeOptions'),
            }"
            :node-props="pageSizeNodeProps"
            class="page-size"
            @update:show="pageSizeOpen = $event"
            @update:value="roles.setPageSize"
          />
          <nav class="pagination-buttons" :aria-label="t('roles.paginationAria')">
            <NButton :disabled="saving || query.page <= 1" @click="query.page -= 1">
              {{ t('common.previousPage') }}
            </NButton>
            <span aria-live="polite">
              {{ query.page }} / {{ Math.max(1, pagination.total_pages) }}
            </span>
            <NButton :disabled="saving || !pagination.has_next" @click="query.page += 1">
              {{ t('common.nextPage') }}
            </NButton>
          </nav>
        </div>
      </div>
    </section>
  </div>

  <NModal
    :show="editorOpen"
    preset="card"
    :title="editingId ? t('roles.edit') : t('roles.create')"
    role="dialog"
    aria-modal="true"
    :aria-label="editingId ? t('roles.edit') : t('roles.create')"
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
        :aria-label="t('common.closeDialog')"
        :disabled="saving"
        @click="roles.closeEditor"
      >
        <AppIcon name="close" />
      </NButton>
    </template>
    <div v-if="detailLoading" role="status">
      <p>{{ t('roles.detailLoading') }}</p>
      <NSkeleton text :repeat="3" />
    </div>
    <NAlert v-else-if="detailError" type="error" :title="t('roles.detailLoadFailed')" role="alert">
      <p>{{ detailError }}</p>
      <NButton @click="roles.loadDetail">{{ t('roles.retryDetail') }}</NButton>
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
    :title="t('roles.statusTitle', { action: statusAction })"
    role="dialog"
    aria-modal="true"
    :aria-label="t('roles.statusTitle', { action: statusAction })"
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
        :aria-label="t('common.closeDialog')"
        :disabled="saving"
        @click="roles.closeStatus"
      >
        <AppIcon name="close" />
      </NButton>
    </template>
    <p class="status-question">
      {{ t('roles.confirmStatus', { action: statusAction, name: statusTargetLabel }) }}
    </p>
    <p class="muted status-description">{{ statusDescription }}</p>
    <NAlert
      v-if="mutationError"
      type="error"
      :title="t('roles.statusUpdateFailed')"
      role="alert"
      class="status-error"
    >
      {{ mutationError }}
    </NAlert>
    <div class="button-row status-actions">
      <NButton :disabled="saving" @click="roles.closeStatus">{{ t('common.cancel') }}</NButton>
      <NButton type="primary" :loading="saving" :disabled="saving" @click="roles.confirmStatus">
        {{ t('common.confirmAction', { action: statusAction }) }}
      </NButton>
    </div>
  </NModal>
  <NModal
    :show="Boolean(deleteTarget)"
    preset="card"
    :title="t('roles.deleteTitle')"
    role="dialog"
    aria-modal="true"
    :aria-label="t('roles.deleteTitle')"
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
        :aria-label="t('common.closeDialog')"
        :disabled="saving"
        @click="roles.closeDelete"
      >
        <AppIcon name="close" />
      </NButton>
    </template>
    <p class="status-question">
      {{ t('roles.confirmDelete', { name: deleteTargetLabel }) }}
    </p>
    <p class="muted status-description">
      {{ deleteDescription }}
    </p>
    <NAlert
      v-if="mutationError"
      type="error"
      :title="t('roles.deleteFailed')"
      role="alert"
      class="status-error"
    >
      {{ mutationError }}
    </NAlert>
    <div class="button-row status-actions">
      <NButton :disabled="saving" @click="roles.closeDelete">{{ t('common.cancel') }}</NButton>
      <NButton type="error" :loading="saving" :disabled="saving" @click="roles.confirmDelete">
        {{ t('roles.confirmDeleteAction') }}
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
