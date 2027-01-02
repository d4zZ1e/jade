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
import TenantForm from '@/components/tenants/TenantForm.vue'
import AppIcon from '@/components/AppIcon.vue'
import { useDelayedLoading } from '@/composables/useDelayedLoading'
import { useOperationMessage } from '@/composables/useOperationMessage'
import { useTenants } from '@/composables/useTenants'
import type { Tenant, TenantStatus } from '@/types/tenant'
import { formatDateTime, t } from '@/i18n'

const tenants = useTenants()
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
  editingTenant,
  detailLoading,
  detailError,
  statusTarget,
} = tenants
const message = useOperationMessage(success)
const showLoading = useDelayedLoading(loading)
const refreshList = async () => {
  if (loading.value) return
  if (await tenants.load()) message.success(t('tenants.refreshed'))
}
const pageSizeOptions = computed(() =>
  [10, 20, 50, 100].map((size) => ({ label: t('common.perPage', { size }), value: size })),
)
const pageSizeOpen = ref(false)
const pageSizeNodeProps: NonNullable<SelectProps['nodeProps']> = (option) => ({
  role: 'option',
  'aria-selected': 'value' in option && option.value === query.page_size,
})
const columns = computed<DataTableColumns<Tenant>>(() => [
  {
    title: t('common.tenantName'),
    key: 'name',
    width: 160,
    render: (row) => h('span', { class: 'tenant-name' }, row.name),
  },
  {
    title: t('common.tenantCode'),
    key: 'code',
    width: 150,
    render: (row) => h('code', row.code),
  },
  { title: t('common.tenantId'), key: 'id', width: 180, render: (row) => h('code', row.id) },
  {
    title: t('common.status'),
    key: 'status',
    width: 80,
    render: (row) =>
      h(
        'span',
        { class: ['tenant-status', { 'is-active': row.status === 'active' }] },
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
            'aria-label': t('common.editAria', { name: row.name }),
            onClick: () => tenants.openEditor(row),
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
              name: row.name,
            }),
            onClick: () => tenants.openStatus(row),
          },
          {
            default: () => (row.status === 'active' ? t('common.disable') : t('common.enable')),
          },
        ),
      ]),
  },
])
const rowKey = (row: Tenant) => row.id
const statusAction = computed(() =>
  statusTarget.value?.status === 'active' ? t('common.disable') : t('common.enable'),
)
const setStatus = (value: string | number) =>
  tenants.setStatus(value === 'all' ? undefined : (value as TenantStatus))
</script>

<template>
  <div class="tenants-page">
    <h1 class="sr-only">{{ t('nav.tenants') }}</h1>
    <section class="panel tenant-filter-card" aria-labelledby="tenants-filter-title">
      <h2 id="tenants-filter-title" class="sr-only">{{ t('common.filterConditions') }}</h2>
      <div class="tenant-toolbar">
        <div class="filter-field">
          <span id="tenant-status-label">{{ t('common.status') }}</span>
          <NRadioGroup
            :value="query.status ?? 'all'"
            name="tenant-status"
            role="radiogroup"
            aria-labelledby="tenant-status-label"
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
    <section class="panel tenant-list-card" aria-labelledby="tenants-list-title">
      <div class="panel-header">
        <h2 id="tenants-list-title">{{ t('tenants.listTitle') }}</h2>
        <div class="button-row tenant-list-actions">
          <NButton type="primary" :disabled="saving" @click="tenants.openEditor()">
            {{ t('tenants.create') }}
          </NButton>
          <NButton :loading="showLoading" :disabled="loading || saving" @click="refreshList">
            {{ t('common.refreshList') }}
          </NButton>
        </div>
      </div>
      <div class="tenant-content" :aria-busy="loading">
        <NAlert
          v-if="error && items.length"
          type="error"
          :title="t('tenants.loadFailed')"
          role="alert"
          class="tenant-error tenant-refresh-error"
        >
          <p>{{ error }}</p>
          <NButton @click="refreshList">{{ t('common.retry') }}</NButton>
        </NAlert>
        <div v-if="showLoading && !items.length" role="status" class="tenant-loading">
          <p>{{ t('tenants.loading') }}</p>
          <NSkeleton text :repeat="4" />
        </div>
        <NAlert
          v-else-if="error && !items.length"
          type="error"
          :title="t('tenants.loadFailed')"
          role="alert"
          class="tenant-error"
        >
          <p>{{ error }}</p>
          <NButton @click="refreshList">{{ t('common.retry') }}</NButton>
        </NAlert>
        <div v-else-if="!loading && !items.length" class="tenant-empty">
          <NEmpty :description="query.status ? t('tenants.emptyFiltered') : t('tenants.empty')" />
          <p class="muted">
            {{ query.status ? t('tenants.emptyFilteredHint') : t('tenants.emptyHint') }}
          </p>
        </div>
        <div
          v-else-if="items.length"
          role="region"
          :aria-label="t('tenants.tableAria')"
          tabindex="0"
          class="tenant-table"
        >
          <NDataTable
            :columns="columns"
            :data="items"
            :row-key="rowKey"
            :bordered="false"
            :style="{ minWidth: '880px' }"
          />
        </div>
      </div>
      <div
        v-if="pagination && (items.length || (!showLoading && !error))"
        class="tenant-pagination"
      >
        <p class="muted">{{ t('tenants.total', { count: pagination.total }) }}</p>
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
              'aria-controls': 'tenant-page-size-options',
            }"
            :menu-props="{
              id: 'tenant-page-size-options',
              role: 'listbox',
              'aria-label': t('common.pageSizeOptions'),
            }"
            :node-props="pageSizeNodeProps"
            class="page-size"
            @update:show="pageSizeOpen = $event"
            @update:value="tenants.setPageSize"
          />
          <nav class="pagination-buttons" :aria-label="t('tenants.paginationAria')">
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
    :title="editingId ? t('tenants.edit') : t('tenants.create')"
    role="dialog"
    aria-modal="true"
    :aria-label="editingId ? t('tenants.edit') : t('tenants.create')"
    class="tenant-modal"
    :style="{ width: 'min(520px, calc(100vw - 32px))' }"
    :mask-closable="!saving"
    :close-on-esc="!saving"
    :closable="false"
    :auto-focus="false"
    @update:show="tenants.closeEditor"
  >
    <template #header-extra>
      <NButton
        quaternary
        circle
        :aria-label="t('common.closeDialog')"
        :disabled="saving"
        @click="tenants.closeEditor"
      >
        <AppIcon name="close" />
      </NButton>
    </template>
    <div v-if="detailLoading" role="status">
      <p>{{ t('tenants.detailLoading') }}</p>
      <NSkeleton text :repeat="3" />
    </div>
    <NAlert v-else-if="detailError" type="error" :title="t('common.detailLoadFailed')" role="alert">
      <p>{{ detailError }}</p>
      <NButton @click="tenants.loadDetail">{{ t('common.retryDetail') }}</NButton>
    </NAlert>
    <TenantForm
      v-else-if="!editingId || editingTenant"
      :key="editingId ?? 'new'"
      :tenant="editingTenant"
      :pending="saving"
      :error="mutationError"
      :code-conflict="codeConflict"
      @submit="tenants.saveTenant"
      @cancel="tenants.closeEditor"
    />
  </NModal>
  <NModal
    :show="Boolean(statusTarget)"
    preset="card"
    :title="t('tenants.statusTitle', { action: statusAction })"
    role="dialog"
    aria-modal="true"
    :aria-label="t('tenants.statusTitle', { action: statusAction })"
    class="tenant-modal"
    :style="{ width: 'min(480px, calc(100vw - 32px))' }"
    :mask-closable="!saving"
    :close-on-esc="!saving"
    :closable="false"
    :auto-focus="false"
    @update:show="tenants.closeStatus"
  >
    <template #header-extra>
      <NButton
        quaternary
        circle
        :aria-label="t('common.closeDialog')"
        :disabled="saving"
        @click="tenants.closeStatus"
      >
        <AppIcon name="close" />
      </NButton>
    </template>
    <p class="status-question">
      {{
        t('tenants.confirmStatus', {
          action: statusAction,
          name: statusTarget?.name ?? '',
        })
      }}
    </p>
    <p class="muted status-description">
      {{
        t(
          statusTarget?.status === 'active'
            ? 'tenants.disableDescription'
            : 'tenants.enableDescription',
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
      <NButton :disabled="saving" @click="tenants.closeStatus">{{ t('common.cancel') }}</NButton>
      <NButton type="primary" :loading="saving" :disabled="saving" @click="tenants.confirmStatus">
        {{ t('common.confirmAction', { action: statusAction }) }}
      </NButton>
    </div>
  </NModal>
</template>

<style scoped>
.tenants-page {
  display: flex;
  flex-direction: column;
  flex: 1;
  gap: var(--layout-gap, 12px);
  min-width: 0;
}
.tenant-list-card {
  display: flex;
  flex-direction: column;
  flex: 1;
}
.tenant-list-card .panel-header {
  align-items: center;
  gap: 8px;
  margin-bottom: 10px;
}
.tenant-toolbar {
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
.tenant-content {
  min-height: 0;
}
.tenant-loading {
  padding: 12px 0;
}
.tenant-loading p {
  margin-bottom: 12px;
  color: var(--color-text-muted);
}
.tenant-empty {
  display: grid;
  justify-items: center;
  gap: 8px;
  padding: 24px 12px;
  text-align: center;
}
.tenant-table {
  overflow: auto;
  border: 1px solid var(--color-divider);
  border-radius: var(--radius-card, 8px);
}
.tenant-table :deep(td) {
  overflow-wrap: anywhere;
}
.tenant-table :deep(.n-button) {
  min-height: var(--control-height-small);
}
.tenant-table :deep(.tenant-name) {
  font-weight: 600;
}
.tenant-table :deep(code) {
  font-size: 12px;
}
.tenant-table :deep(.tenant-status) {
  display: inline-block;
  padding: 2px 6px;
  font-size: 12px;
  border-radius: 4px;
  color: var(--color-text-muted);
  background: color-mix(in srgb, var(--color-text-muted) 8%, var(--color-surface));
}
.tenant-table :deep(.tenant-status.is-active) {
  color: var(--color-primary);
  background: color-mix(in srgb, var(--color-primary) 8%, var(--color-surface));
}
.tenant-pagination,
.pagination-controls,
.pagination-buttons {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.tenant-pagination {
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
.tenant-error,
.status-error {
  overflow-wrap: anywhere;
}
.tenant-refresh-error {
  margin-bottom: 10px;
}
.tenant-error p {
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
  .tenant-list-actions {
    flex-wrap: nowrap;
  }
  .tenant-pagination {
    align-items: flex-start;
  }
}
</style>
