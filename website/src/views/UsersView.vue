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
import { formatDateTime, t } from '@/i18n'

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
  if (await users.load()) message.success(t('users.refreshed'))
}
const pageSizeOptions = computed(() =>
  [10, 20, 50, 100].map((size) => ({ label: t('common.perPage', { size }), value: size })),
)
const pageSizeOpen = ref(false)
const pageSizeNodeProps: NonNullable<SelectProps['nodeProps']> = (option) => ({
  role: 'option',
  'aria-selected': 'value' in option && option.value === query.page_size,
})
const columns = computed<DataTableColumns<User>>(() => [
  {
    title: t('common.username'),
    key: 'username',
    width: 160,
    render: (row) => h('span', { class: 'user-name' }, row.username),
  },
  {
    title: t('common.displayName'),
    key: 'display_name',
    width: 140,
    render: (row) => h('span', { class: row.display_name ? '' : 'muted' }, row.display_name || '—'),
  },
  { title: t('common.email'), key: 'email', width: 220 },
  { title: t('common.userId'), key: 'id', width: 180, render: (row) => h('code', row.id) },
  {
    title: t('common.status'),
    key: 'status',
    width: 80,
    render: (row) =>
      h(
        'span',
        { class: ['user-status', { 'is-active': row.status === 'active' }] },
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
            'aria-label': t('common.editAria', { name: row.username }),
            onClick: () => users.openEditor(row),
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
              name: row.username,
            }),
            onClick: () => users.openStatus(row),
          },
          {
            default: () => (row.status === 'active' ? t('common.disable') : t('common.enable')),
          },
        ),
      ]),
  },
])
const rowKey = (row: User) => row.id
const statusAction = computed(() =>
  statusTarget.value?.status === 'active' ? t('common.disable') : t('common.enable'),
)
const statusTargetLabel = computed(() => {
  const user = statusTarget.value
  if (!user) return ''
  return user.display_name
    ? t('common.nameWithDetail', { name: user.display_name, detail: user.username })
    : user.username
})
const setStatus = (value: string | number) =>
  users.setStatus(value === 'all' ? undefined : (value as UserStatus))
</script>

<template>
  <div class="users-page">
    <h1 class="sr-only">{{ t('nav.users') }}</h1>
    <section class="panel user-filter-card" aria-labelledby="users-filter-title">
      <h2 id="users-filter-title" class="sr-only">{{ t('common.filterConditions') }}</h2>
      <div class="user-toolbar">
        <div class="filter-field">
          <span id="user-status-label">{{ t('common.status') }}</span>
          <NRadioGroup
            :value="query.status ?? 'all'"
            name="user-status"
            role="radiogroup"
            aria-labelledby="user-status-label"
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
    <section class="panel user-list-card" aria-labelledby="users-list-title">
      <div class="panel-header">
        <h2 id="users-list-title">{{ t('users.listTitle') }}</h2>
        <div class="button-row user-list-actions">
          <NButton type="primary" :disabled="saving" @click="users.openEditor()">
            {{ t('users.create') }}
          </NButton>
          <NButton :loading="showLoading" :disabled="loading || saving" @click="refreshList">
            {{ t('common.refreshList') }}
          </NButton>
        </div>
      </div>
      <div class="user-content" :aria-busy="loading">
        <NAlert
          v-if="error && items.length"
          type="error"
          :title="t('users.loadFailed')"
          role="alert"
          class="user-error user-refresh-error"
        >
          <p>{{ error }}</p>
          <NButton @click="refreshList">{{ t('common.retry') }}</NButton>
        </NAlert>
        <div v-if="showLoading && !items.length" role="status" class="user-loading">
          <p>{{ t('users.loading') }}</p>
          <NSkeleton text :repeat="4" />
        </div>
        <NAlert
          v-else-if="error && !items.length"
          type="error"
          :title="t('users.loadFailed')"
          role="alert"
          class="user-error"
        >
          <p>{{ error }}</p>
          <NButton @click="refreshList">{{ t('common.retry') }}</NButton>
        </NAlert>
        <div v-else-if="!loading && !items.length" class="user-empty">
          <NEmpty :description="query.status ? t('users.emptyFiltered') : t('users.empty')" />
          <p class="muted">
            {{ query.status ? t('users.emptyFilteredHint') : t('users.emptyHint') }}
          </p>
        </div>
        <div
          v-else-if="items.length"
          role="region"
          :aria-label="t('users.tableAria')"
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
        <p class="muted">{{ t('users.total', { count: pagination.total }) }}</p>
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
              'aria-controls': 'user-page-size-options',
            }"
            :menu-props="{
              id: 'user-page-size-options',
              role: 'listbox',
              'aria-label': t('common.pageSizeOptions'),
            }"
            :node-props="pageSizeNodeProps"
            class="page-size"
            @update:show="pageSizeOpen = $event"
            @update:value="users.setPageSize"
          />
          <nav class="pagination-buttons" :aria-label="t('users.paginationAria')">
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
    :title="editingId ? t('users.edit') : t('users.create')"
    role="dialog"
    aria-modal="true"
    :aria-label="editingId ? t('users.edit') : t('users.create')"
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
        :aria-label="t('common.closeDialog')"
        :disabled="saving"
        @click="users.closeEditor"
      >
        <AppIcon name="close" />
      </NButton>
    </template>
    <div v-if="detailLoading" role="status">
      <p>{{ t('users.detailLoading') }}</p>
      <NSkeleton text :repeat="3" />
    </div>
    <NAlert v-else-if="detailError" type="error" :title="t('common.detailLoadFailed')" role="alert">
      <p>{{ detailError }}</p>
      <NButton @click="users.loadDetail">{{ t('common.retryDetail') }}</NButton>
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
    :title="t('users.statusTitle', { action: statusAction })"
    role="dialog"
    aria-modal="true"
    :aria-label="t('users.statusTitle', { action: statusAction })"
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
        :aria-label="t('common.closeDialog')"
        :disabled="saving"
        @click="users.closeStatus"
      >
        <AppIcon name="close" />
      </NButton>
    </template>
    <p class="status-question">
      {{ t('users.confirmStatus', { action: statusAction, name: statusTargetLabel }) }}
    </p>
    <p class="muted status-description">
      {{
        t(
          statusTarget?.status === 'active'
            ? 'users.disableDescription'
            : 'users.enableDescription',
        )
      }}
    </p>
    <NAlert
      v-if="mutationError"
      type="error"
      :title="t('common.statusUpdateFailed')"
      role="alert"
      class="status-error"
    >
      {{ mutationError }}
    </NAlert>
    <div class="button-row status-actions">
      <NButton :disabled="saving" @click="users.closeStatus">{{ t('common.cancel') }}</NButton>
      <NButton type="primary" :loading="saving" :disabled="saving" @click="users.confirmStatus">
        {{ t('common.confirmAction', { action: statusAction }) }}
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
