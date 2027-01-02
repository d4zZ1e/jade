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
import { formatDateTime, t } from '@/i18n'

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
  if (await members.load()) message.success(t('members.refreshed'))
}
const statusLabels = computed<Record<MemberStatus, string>>(() => ({
  active: t('common.active'),
  disabled: t('common.disabled'),
  removed: t('common.removed'),
}))
const actionLabels = computed<Record<MemberActionKind, string>>(() => ({
  disable: t('common.disable'),
  enable: t('common.enable'),
  remove: t('common.remove'),
  restore: t('common.restore'),
}))
const pageSizeOptions = computed(() =>
  [10, 20, 50, 100].map((size) => ({ label: t('common.perPage', { size }), value: size })),
)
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
const columns = computed<DataTableColumns<Member>>(() => [
  {
    title: t('common.userId'),
    key: 'user_id',
    width: 180,
    render: (row) => h('code', { class: 'member-user-id' }, row.user_id),
  },
  { title: t('common.memberId'), key: 'id', width: 180, render: (row) => h('code', row.id) },
  {
    title: t('common.status'),
    key: 'status',
    width: 88,
    render: (row) =>
      h('span', { class: ['member-status', `is-${row.status}`] }, statusLabels.value[row.status]),
  },
  {
    title: () => h('span', { title: t('common.timezoneHint') }, t('common.createdAt')),
    key: 'created_at',
    width: 160,
    render: (row) => formatDateTime(row.created_at),
  },
  {
    title: () => h('span', { title: t('common.timezoneHint') }, t('common.updatedAt')),
    key: 'updated_at',
    width: 160,
    render: (row) => formatDateTime(row.updated_at),
  },
  {
    title: t('common.actions'),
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
              'aria-label': t('members.editAria', { id: row.user_id }),
              onClick: () => openRoles(row),
            },
            { default: () => t('common.edit') },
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
              'aria-label': t('members.restoreAria', { id: row.user_id }),
              onClick: () => members.openRestore(row),
            },
            { default: () => t('common.restore') },
          ),
        ])
      }
      const toggleLabel = row.status === 'active' ? t('common.disable') : t('common.enable')
      return h('div', { class: 'button-row' }, [
        ...(roleButton ? [roleButton] : []),
        h(
          NButton,
          {
            size: 'tiny',
            text: true,
            type: 'primary',
            disabled: saving.value,
            'aria-label': t('members.toggleAria', {
              action: toggleLabel,
              id: row.user_id,
            }),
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
            'aria-label': t('members.removeAria', { id: row.user_id }),
            onClick: () => members.openRemove(row),
          },
          { default: () => t('common.remove') },
        ),
      ])
    },
  },
])
const rowKey = (row: Member) => row.id
const actionLabel = computed(() => (action.value ? actionLabels.value[action.value.kind] : ''))
const actionTitle = computed(() => t('members.actionTitle', { action: actionLabel.value }))
const actionTargetLabel = computed(() =>
  action.value
    ? t('members.actionTarget', {
        userId: action.value.member.user_id,
        memberId: action.value.member.id,
      })
    : '',
)
const actionDescription = computed(() => {
  switch (action.value?.kind) {
    case 'disable':
      return t('members.disableDescription')
    case 'enable':
      return t('members.enableDescription')
    case 'remove':
      return t('members.removeDescription')
    case 'restore':
      return t('members.restoreDescription')
  }
  return ''
})
const actionConfirmType = computed(() => (action.value?.kind === 'remove' ? 'error' : 'primary'))
const setStatus = (value: string | number) =>
  members.setStatus(value === 'all' ? undefined : (value as MemberStatus))
</script>

<template>
  <div class="members-page">
    <h1 class="sr-only">{{ t('nav.members') }}</h1>
    <section class="panel member-filter-card" aria-labelledby="members-filter-title">
      <h2 id="members-filter-title" class="sr-only">{{ t('common.filterConditions') }}</h2>
      <div class="member-toolbar">
        <div class="filter-field">
          <span id="member-status-label">{{ t('common.status') }}</span>
          <NRadioGroup
            :value="query.status ?? 'all'"
            name="member-status"
            role="radiogroup"
            aria-labelledby="member-status-label"
            :disabled="saving"
            @update:value="setStatus"
          >
            <NRadioButton value="all">{{ t('common.all') }}</NRadioButton>
            <NRadioButton value="active">{{ t('common.active') }}</NRadioButton>
            <NRadioButton value="disabled">{{ t('common.disabled') }}</NRadioButton>
            <NRadioButton value="removed">{{ t('common.removed') }}</NRadioButton>
          </NRadioGroup>
        </div>
      </div>
    </section>
    <section class="panel member-list-card" aria-labelledby="members-list-title">
      <div class="panel-header">
        <h2 id="members-list-title">{{ t('members.listTitle') }}</h2>
        <div class="button-row member-list-actions">
          <NButton type="primary" :disabled="saving" @click="members.openEditor()">
            {{ t('members.add') }}
          </NButton>
          <NButton :loading="showLoading" :disabled="loading || saving" @click="refreshList">
            {{ t('common.refreshList') }}
          </NButton>
        </div>
      </div>
      <div class="member-content" :aria-busy="loading">
        <NAlert
          v-if="error && items.length"
          type="error"
          :title="t('members.loadFailed')"
          role="alert"
          class="member-error member-refresh-error"
        >
          <p>{{ error }}</p>
          <NButton @click="refreshList">{{ t('common.retry') }}</NButton>
        </NAlert>
        <div v-if="showLoading && !items.length" role="status" class="member-loading">
          <p>{{ t('members.loading') }}</p>
          <NSkeleton text :repeat="4" />
        </div>
        <NAlert
          v-else-if="error && !items.length"
          type="error"
          :title="t('members.loadFailed')"
          role="alert"
          class="member-error"
        >
          <p>{{ error }}</p>
          <NButton @click="refreshList">{{ t('common.retry') }}</NButton>
        </NAlert>
        <div v-else-if="!loading && !items.length" class="member-empty">
          <NEmpty :description="query.status ? t('members.emptyFiltered') : t('members.empty')" />
          <p class="muted">
            {{ query.status ? t('members.emptyFilteredHint') : t('members.emptyHint') }}
          </p>
        </div>
        <div
          v-else-if="items.length"
          role="region"
          :aria-label="t('members.tableAria')"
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
        <p class="muted">{{ t('members.total', { count: pagination.total }) }}</p>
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
              'aria-controls': 'member-page-size-options',
            }"
            :menu-props="{
              id: 'member-page-size-options',
              role: 'listbox',
              'aria-label': t('common.pageSizeOptions'),
            }"
            :node-props="pageSizeNodeProps"
            class="page-size"
            @update:show="pageSizeOpen = $event"
            @update:value="members.setPageSize"
          />
          <nav class="pagination-buttons" :aria-label="t('members.paginationAria')">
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
    :title="t('members.add')"
    role="dialog"
    aria-modal="true"
    :aria-label="t('members.add')"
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
        :aria-label="t('common.closeDialog')"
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
        :aria-label="t('common.closeDialog')"
        :disabled="saving"
        @click="members.closeAction"
      >
        <AppIcon name="close" />
      </NButton>
    </template>
    <p class="status-question">
      {{ t('members.confirmAction', { action: actionLabel, target: actionTargetLabel }) }}
    </p>
    <p class="muted status-description">{{ actionDescription }}</p>
    <NAlert
      v-if="mutationError"
      type="error"
      :title="t('members.actionFailed', { action: actionLabel })"
      role="alert"
      class="status-error"
    >
      {{ mutationError }}
    </NAlert>
    <div class="button-row status-actions">
      <NButton :disabled="saving" @click="members.closeAction">{{ t('common.cancel') }}</NButton>
      <NButton
        :type="actionConfirmType"
        :loading="saving"
        :disabled="saving"
        @click="members.confirmAction"
      >
        {{ t('common.confirmAction', { action: actionLabel }) }}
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
