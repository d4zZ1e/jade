<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { NAlert, NButton, NEmpty, NModal, NSelect, NSkeleton } from 'naive-ui'
import type { SelectProps } from 'naive-ui'
import AppIcon from '@/components/AppIcon.vue'
import { useMemberRoles } from '@/composables/useMemberRoles'
import { useOperationMessage } from '@/composables/useOperationMessage'
import type { Member } from '@/types/member'
import { formatDateTime, t } from '@/i18n'

const props = defineProps<{
  member: Member | null
  canAssignRoles: boolean
}>()
const emit = defineEmits<{ close: [] }>()

const {
  target,
  assigned,
  availableRoles,
  assignedLoading,
  catalogLoading,
  assignedError,
  catalogError,
  selectedRoleId,
  saving,
  assigning,
  unassigningId,
  success,
  mutationError,
  confirmingRole,
  open,
  close,
  retryAssigned,
  retryCatalog,
  selectRole,
  assign,
  requestUnassign,
  cancelUnassign,
  confirmUnassign,
} = useMemberRoles()
useOperationMessage(success)

watch(
  () => props.member,
  (member) => {
    if (member) open(member)
    else close()
  },
  { immediate: true },
)

const roleSelectOpen = ref(false)
const formatTime = (value: string) => formatDateTime(value)
const roleOptions = computed(() =>
  availableRoles.value.map((role) => ({
    label: t('common.nameWithDetail', { name: role.name, detail: role.code }),
    value: role.id,
  })),
)
const roleNodeProps: NonNullable<SelectProps['nodeProps']> = (option) => ({
  role: 'option',
  'aria-selected': 'value' in option && option.value === selectedRoleId.value,
})
const statusText = computed(() => {
  switch (target.value?.status) {
    case 'active':
      return t('common.active')
    case 'disabled':
      return t('common.disabled')
    case 'removed':
      return t('common.removed')
    default:
      return ''
  }
})
const memberStatusNote = computed(() => {
  if (target.value?.status === 'disabled') return t('memberRoles.disabledNote')
  if (target.value?.status === 'removed') return t('memberRoles.removedNote')
  return ''
})
const memberCanAssign = computed(() => target.value?.status === 'active' && props.canAssignRoles)
const requestClose = () => {
  if (saving.value) return
  close()
  emit('close')
}
const handleShow = (value: boolean) => {
  if (!value) requestClose()
}
</script>

<template>
  <NModal
    :show="Boolean(member)"
    preset="card"
    :title="t('memberRoles.editTitle')"
    role="dialog"
    aria-modal="true"
    :aria-label="t('memberRoles.editTitle')"
    class="member-role-modal"
    :style="{ width: 'min(600px, calc(100vw - 32px))' }"
    :mask-closable="!saving"
    :close-on-esc="!saving"
    :closable="false"
    :auto-focus="false"
    @update:show="handleShow"
  >
    <template #header-extra>
      <NButton
        id="member-role-close"
        quaternary
        circle
        :aria-label="t('common.closeDialog')"
        :disabled="saving"
        @click="requestClose"
      >
        <AppIcon name="close" />
      </NButton>
    </template>
    <section
      v-if="target"
      class="member-role-section member-role-info-section"
      aria-labelledby="member-info-title"
    >
      <h3 id="member-info-title">{{ t('memberRoles.infoTitle') }}</h3>
      <dl class="member-role-info-grid">
        <div class="member-role-info-item">
          <dt>{{ t('common.userId') }}</dt>
          <dd>
            <code>{{ target.user_id }}</code>
          </dd>
        </div>
        <div class="member-role-info-item">
          <dt>{{ t('common.memberId') }}</dt>
          <dd>
            <code>{{ target.id }}</code>
          </dd>
        </div>
        <div class="member-role-info-item">
          <dt>{{ t('common.status') }}</dt>
          <dd>
            <span class="member-role-status" :class="`is-${target.status}`">{{ statusText }}</span>
          </dd>
        </div>
        <div class="member-role-info-item">
          <dt>{{ t('common.createdAt') }}</dt>
          <dd>{{ formatTime(target.created_at) }}</dd>
        </div>
        <div class="member-role-info-item">
          <dt>{{ t('common.updatedAt') }}</dt>
          <dd>{{ formatTime(target.updated_at) }}</dd>
        </div>
      </dl>
    </section>
    <NAlert v-if="memberStatusNote" type="warning" class="member-role-note">
      {{ memberStatusNote }}
    </NAlert>
    <NAlert
      v-if="mutationError"
      type="error"
      :title="t('memberRoles.operationFailed')"
      role="alert"
      class="member-role-error"
    >
      <p>{{ mutationError }}</p>
    </NAlert>
    <section
      class="member-role-section"
      aria-labelledby="assigned-roles-title"
      :aria-busy="assignedLoading"
    >
      <div class="member-role-section-header">
        <h3 id="assigned-roles-title">{{ t('memberRoles.assignedTitle') }}</h3>
        <span class="muted">{{ t('common.itemsCount', { count: assigned.length }) }}</span>
      </div>
      <div v-if="assignedLoading && !assigned.length" role="status" class="member-role-loading">
        <p>{{ t('memberRoles.assignedLoading') }}</p>
        <NSkeleton text :repeat="2" />
      </div>
      <template v-else>
        <NAlert
          v-if="assignedError"
          type="error"
          :title="t('memberRoles.assignedLoadFailed')"
          role="alert"
          class="member-role-error"
        >
          <p>{{ assignedError }}</p>
          <NButton size="small" :disabled="saving" @click="retryAssigned">
            {{ t('memberRoles.retryAssigned') }}
          </NButton>
        </NAlert>
        <div v-if="!assignedError && !assigned.length" class="member-role-empty">
          <NEmpty :description="t('memberRoles.assignedEmpty')" />
        </div>
        <ul
          v-if="assigned.length"
          class="member-role-list"
          :aria-label="t('memberRoles.assignedListAria')"
        >
          <li v-for="role in assigned" :key="role.id" class="member-role-item">
            <div class="member-role-summary">
              <span class="member-role-name">{{ role.name }}</span>
              <code>{{ role.code }}</code>
              <span v-if="role.is_system" class="member-role-badge">
                {{ t('common.systemRole') }}
              </span>
              <span class="member-role-status" :class="`is-${role.status}`">
                {{ role.status === 'active' ? t('common.active') : t('common.disabled') }}
              </span>
            </div>
            <div
              v-if="confirmingRole?.id === role.id"
              class="member-role-confirm"
              role="group"
              :aria-label="t('memberRoles.confirmUnassignAria', { code: role.code })"
            >
              <span>{{ t('memberRoles.confirmUnassignQuestion') }}</span>
              <NButton
                size="tiny"
                type="error"
                :loading="unassigningId === role.id"
                :disabled="saving"
                @click="confirmUnassign"
              >
                {{ t('memberRoles.confirmUnassign') }}
              </NButton>
              <NButton size="tiny" :disabled="saving" @click="cancelUnassign">
                {{ t('common.cancel') }}
              </NButton>
            </div>
            <NButton
              v-else-if="canAssignRoles"
              size="tiny"
              text
              type="error"
              :disabled="saving"
              :aria-label="t('memberRoles.unassignAria', { code: role.code })"
              @click="requestUnassign(role)"
            >
              {{ t('memberRoles.unassign') }}
            </NButton>
          </li>
        </ul>
      </template>
    </section>
    <section class="member-role-section" aria-labelledby="assign-role-title">
      <h3 id="assign-role-title">{{ t('memberRoles.assignTitle') }}</h3>
      <p v-if="target && target.status !== 'active'" class="muted member-role-help">
        {{ t('memberRoles.inactiveMember') }}
      </p>
      <p v-else-if="!canAssignRoles" class="muted member-role-help">
        {{ t('memberRoles.readOnly') }}
      </p>
      <template v-else>
        <div v-if="catalogLoading" role="status" class="member-role-loading">
          <p>{{ t('memberRoles.catalogLoading') }}</p>
          <NSkeleton text :repeat="2" />
        </div>
        <NAlert
          v-else-if="catalogError"
          type="error"
          :title="t('memberRoles.catalogLoadFailed')"
          role="alert"
          class="member-role-error"
        >
          <p>{{ catalogError }}</p>
          <NButton size="small" :disabled="saving" @click="retryCatalog">
            {{ t('memberRoles.retryCatalog') }}
          </NButton>
        </NAlert>
        <div v-else-if="!availableRoles.length" class="member-role-empty">
          <NEmpty :description="t('memberRoles.catalogEmpty')" />
          <p class="muted member-role-help">{{ t('memberRoles.catalogEmptyHint') }}</p>
        </div>
        <div v-else class="member-role-assign">
          <NSelect
            :value="selectedRoleId"
            :options="roleOptions"
            :placeholder="t('memberRoles.selectPlaceholder')"
            filterable
            :disabled="saving"
            :input-props="{
              id: 'member-role-select',
              role: 'combobox',
              'aria-label': t('memberRoles.selectPlaceholder'),
              'aria-expanded': roleSelectOpen,
              'aria-controls': 'member-role-options',
            }"
            :menu-props="{
              id: 'member-role-options',
              role: 'listbox',
              'aria-label': t('memberRoles.optionsAria'),
            }"
            :node-props="roleNodeProps"
            class="member-role-select"
            @update:show="roleSelectOpen = $event"
            @update:value="selectRole"
          />
          <NButton
            type="primary"
            :loading="assigning"
            :disabled="!selectedRoleId || saving || !memberCanAssign"
            @click="assign"
          >
            {{ t('memberRoles.assign') }}
          </NButton>
        </div>
      </template>
    </section>
    <div class="member-role-footer">
      <NButton :disabled="saving" @click="requestClose">{{ t('common.close') }}</NButton>
    </div>
  </NModal>
</template>

<style scoped>
.member-role-info-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(160px, 1fr));
  gap: 10px 16px;
  margin: 0;
}
.member-role-info-item {
  display: grid;
  gap: 3px;
  min-width: 0;
}
.member-role-info-item dt {
  font-size: 12px;
  color: var(--color-text-muted);
}
.member-role-info-item dd {
  margin: 0;
  font-size: 13px;
  overflow-wrap: anywhere;
}
.member-role-info-item code {
  font-size: 12px;
  overflow-wrap: anywhere;
}
.member-role-note,
.member-role-error {
  margin-bottom: 12px;
}
.member-role-error {
  overflow-wrap: anywhere;
}
.member-role-error p {
  margin-bottom: 8px;
}
.member-role-section + .member-role-section {
  margin-top: 16px;
  padding-top: 16px;
  border-top: 1px solid var(--color-divider);
}
.member-role-section h3 {
  margin: 0 0 8px;
  font-size: 14px;
  line-height: 1.5;
}
.member-role-section-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  margin-bottom: 8px;
}
.member-role-section-header h3 {
  margin: 0;
}
.member-role-loading {
  padding: 4px 0;
}
.member-role-loading p {
  margin-bottom: 8px;
  color: var(--color-text-muted);
}
.member-role-list {
  display: grid;
  gap: 8px;
  max-height: 220px;
  padding: 0;
  margin: 0;
  overflow-y: auto;
  list-style: none;
}
.member-role-item {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 8px 12px;
  min-width: 0;
  padding: 8px 10px;
  border: 1px solid var(--color-divider);
  border-radius: var(--radius-card, 8px);
}
.member-role-summary {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px 8px;
  min-width: 0;
}
.member-role-name {
  font-weight: 600;
}
.member-role-summary code {
  font-size: 12px;
  overflow-wrap: anywhere;
}
.member-role-badge,
.member-role-status {
  display: inline-block;
  padding: 2px 6px;
  font-size: 12px;
  border-radius: 4px;
  color: var(--color-text-muted);
  background: color-mix(in srgb, var(--color-text-muted) 8%, var(--color-surface));
}
.member-role-status.is-active {
  color: var(--color-primary);
  background: color-mix(in srgb, var(--color-primary) 8%, var(--color-surface));
}
.member-role-status.is-removed {
  color: var(--color-danger);
  background: color-mix(in srgb, var(--color-danger) 8%, var(--color-surface));
}
.member-role-confirm {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  font-size: 12px;
}
.member-role-assign {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}
.member-role-select {
  flex: 1 1 200px;
  min-width: 0;
}
.member-role-help {
  margin: 0;
  font-size: 12px;
}
.member-role-empty {
  display: grid;
  justify-items: center;
  gap: 6px;
  padding: 12px;
  text-align: center;
}
.member-role-footer {
  display: flex;
  justify-content: flex-end;
  margin-top: 16px;
}
</style>
