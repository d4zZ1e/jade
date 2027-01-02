<script setup lang="ts">
import { computed, h, nextTick, reactive, ref, watch } from 'vue'
import { NAlert, NButton, NForm, NFormItem, NInput, NSkeleton, NTree } from 'naive-ui'
import type { TreeOption } from 'naive-ui'
import {
  normalizeRoleCode,
  validateRoleCode,
  validateRoleDescription,
  validateRoleName,
} from '@/types/role'
import type {
  Permission,
  PermissionBindingProgress,
  Role,
  RoleInput,
  RoleScope,
} from '@/types/role'
import { t } from '@/i18n'
import type { MessageKey } from '@/i18n'

type FormField = 'code' | 'name' | 'description' | 'permission'
interface PermissionTreeNode extends TreeOption {
  kind: 'resource' | 'permission'
  resourceCode?: string
  permissionCode?: string
  action?: string
  description?: string | null
}

const permissionKeyPrefix = 'permission:'
const resourceKeyPrefix = 'resource:'
const resourceOrder: Record<RoleScope, string[]> = {
  platform: [
    'platform:user',
    'platform:credential',
    'platform:tenant',
    'platform:resource',
    'platform:permission',
    'platform:role',
  ],
  tenant: ['iam:member', 'iam:permission', 'iam:role'],
}
const resourceLabelKeys: Record<string, MessageKey> = {
  'platform:user': 'roleForm.resource.platform:user',
  'platform:credential': 'roleForm.resource.platform:credential',
  'platform:tenant': 'roleForm.resource.platform:tenant',
  'platform:resource': 'roleForm.resource.platform:resource',
  'platform:permission': 'roleForm.resource.platform:permission',
  'platform:role': 'roleForm.resource.platform:role',
  'iam:member': 'roleForm.resource.iam:member',
  'iam:permission': 'roleForm.resource.iam:permission',
  'iam:role': 'roleForm.resource.iam:role',
}
const actionOrder = ['read', 'create', 'update', 'write', 'grant', 'revoke', 'delete', 'assign']
const actionLabelKeys: Record<string, MessageKey> = {
  read: 'roleForm.action.read',
  create: 'roleForm.action.create',
  update: 'roleForm.action.update',
  write: 'roleForm.action.write',
  grant: 'roleForm.action.grant',
  revoke: 'roleForm.action.revoke',
  delete: 'roleForm.action.delete',
  assign: 'roleForm.action.assign',
}
const resourceLabel = (code: string) => {
  const key = resourceLabelKeys[code]
  return key ? t(key) : code
}
const actionLabel = (action: string) => {
  const key = actionLabelKeys[action]
  return key ? t(key) : action
}
const resourceRank = (code: string) => {
  const order = resourceOrder[props.scope]
  const index = order.indexOf(code)
  return index < 0 ? order.length : index
}
const actionRank = (action: string) => {
  const index = actionOrder.indexOf(action)
  return index < 0 ? actionOrder.length : index
}

const props = withDefaults(
  defineProps<{
    scope?: RoleScope
    role: Role | null
    pending: boolean
    error: string
    codeConflict: boolean
    permissions?: Permission[]
    permissionsLoading?: boolean
    permissionsError?: string
    boundPermissions?: Permission[]
    boundPermissionsLoading?: boolean
    boundPermissionsError?: string
    bindingProgress?: PermissionBindingProgress | null
  }>(),
  {
    scope: 'platform',
    permissions: () => [],
    permissionsLoading: false,
    permissionsError: '',
    boundPermissions: () => [],
    boundPermissionsLoading: false,
    boundPermissionsError: '',
    bindingProgress: null,
  },
)
const emit = defineEmits<{
  submit: [input: RoleInput]
  cancel: []
  retryPermissions: []
}>()
const model = reactive<RoleInput>({
  code: props.role?.code ?? '',
  name: props.role?.name ?? '',
  description: props.role?.description ?? '',
})
const errors = reactive<{
  code: MessageKey | ''
  name: MessageKey | ''
  description: MessageKey | ''
  permission: MessageKey | ''
}>({ code: '', name: '', description: '', permission: '' })
const checkedKeys = ref<Array<string | number>>([])
const permissionSelectionInitialized = ref<string | null>(null)
const scopeLabel = computed(() =>
  t(props.scope === 'tenant' ? 'roleForm.scopeTenant' : 'roleForm.scopePlatform'),
)
const summary = ref<HTMLElement>()
const submitted = ref(false)
const submittedCode = ref('')
const fieldsDisabled = computed(() => props.pending || Boolean(props.bindingProgress))
const permissionDataUnavailable = computed(
  () =>
    props.permissionsLoading ||
    Boolean(props.permissionsError) ||
    !props.permissions.length ||
    (Boolean(props.role) &&
      (props.boundPermissionsLoading || Boolean(props.boundPermissionsError))),
)
const selectedPermissionCodes = computed(() => {
  const selected = new Set(
    checkedKeys.value
      .filter(
        (key): key is string => typeof key === 'string' && key.startsWith(permissionKeyPrefix),
      )
      .map((key) => key.slice(permissionKeyPrefix.length)),
  )
  return props.permissions.map((permission) => permission.code).filter((code) => selected.has(code))
})
const permissionTreeData = computed<PermissionTreeNode[]>(() => {
  const groups = new Map<string, Permission[]>()
  for (const permission of props.permissions) {
    const items = groups.get(permission.resource_code)
    if (items) items.push(permission)
    else groups.set(permission.resource_code, [permission])
  }
  return Array.from(groups.entries())
    .sort(
      ([left], [right]) => resourceRank(left) - resourceRank(right) || left.localeCompare(right),
    )
    .map(([resourceCode, items]) => {
      const children: PermissionTreeNode[] = items
        .slice()
        .sort(
          (left, right) =>
            actionRank(left.action) - actionRank(right.action) ||
            left.action.localeCompare(right.action) ||
            left.code.localeCompare(right.code),
        )
        .map((permission) => ({
          key: `${permissionKeyPrefix}${permission.code}`,
          label: `${actionLabel(permission.action)} · ${permission.code}`,
          kind: 'permission',
          permissionCode: permission.code,
          action: permission.action,
          description: permission.description,
          isLeaf: true,
        }))
      return {
        key: `${resourceKeyPrefix}${resourceCode}`,
        label: t('common.nameWithDetail', {
          name: resourceLabel(resourceCode),
          detail: resourceCode,
        }),
        kind: 'resource',
        resourceCode,
        children,
      }
    })
})
watch(
  () =>
    [
      props.role?.id,
      props.permissions,
      props.boundPermissions,
      props.permissionsLoading,
      props.boundPermissionsLoading,
      props.permissionsError,
      props.boundPermissionsError,
    ] as const,
  () => {
    const roleId = props.role?.id ?? null
    if (!roleId) {
      permissionSelectionInitialized.value = null
      return
    }
    if (permissionSelectionInitialized.value === roleId) return
    if (
      props.permissionsLoading ||
      props.boundPermissionsLoading ||
      props.permissionsError ||
      props.boundPermissionsError
    ) {
      return
    }
    const available = new Set(props.permissions.map((permission) => permission.code))
    const bound = new Set<string>()
    for (const permission of props.boundPermissions) {
      if (available.has(permission.code)) bound.add(permission.code)
    }
    checkedKeys.value = [...bound].map((code) => `${permissionKeyPrefix}${code}`)
    permissionSelectionInitialized.value = roleId
  },
  { immediate: true },
)
const renderPermissionLabel = ({ option }: { option: TreeOption }) => {
  const node = option as PermissionTreeNode
  if (node.kind === 'resource') {
    return h('span', { class: 'permission-group-label' }, [
      h('span', resourceLabel(node.resourceCode ?? '')),
      h('code', node.resourceCode ?? ''),
    ])
  }
  return h('span', { class: 'permission-leaf-label', title: node.description ?? undefined }, [
    h('span', actionLabel(node.action ?? '')),
    h('code', node.permissionCode ?? ''),
  ])
}
const permissionNodeProps = ({ option }: { option: TreeOption }) => {
  const node = option as PermissionTreeNode
  if (node.kind === 'resource') {
    const children = node.children ?? []
    const selected = new Set(selectedPermissionCodes.value)
    const selectedCount = children.filter((child) =>
      selected.has((child as PermissionTreeNode).permissionCode ?? ''),
    ).length
    const checked: 'false' | 'true' | 'mixed' =
      selectedCount === 0 ? 'false' : selectedCount === children.length ? 'true' : 'mixed'
    return {
      role: 'treeitem',
      'aria-level': 1,
      'aria-checked': checked,
      'aria-label': t('roleForm.resourceNodeAria', {
        label: resourceLabel(node.resourceCode ?? ''),
        count: children.length,
      }),
    }
  }
  const checked: 'false' | 'true' = selectedPermissionCodes.value.includes(
    node.permissionCode ?? '',
  )
    ? 'true'
    : 'false'
  return {
    role: 'treeitem',
    'aria-level': 2,
    'aria-checked': checked,
    'aria-label': `${actionLabel(node.action ?? '')} ${node.permissionCode ?? ''}`,
  }
}
const handleCheckedKeys = (keys: Array<string | number>) => {
  checkedKeys.value = keys
  if (errors.permission) errors.permission = ''
}
const codeConflictMessage = computed(() =>
  props.codeConflict && submittedCode.value === normalizeRoleCode(model.code)
    ? t('roleForm.codeConflict')
    : '',
)
const nameError = computed(() => (errors.name ? t(errors.name) : ''))
const descriptionError = computed(() => (errors.description ? t(errors.description) : ''))
const permissionError = computed(() => (errors.permission ? t(errors.permission) : ''))
const codeError = computed(() => (errors.code ? t(errors.code) : '') || codeConflictMessage.value)
const fieldError = (field: FormField) => {
  if (field === 'code') return codeError.value
  if (field === 'name') return nameError.value
  if (field === 'description') return descriptionError.value
  return permissionError.value
}
const invalidFields = computed<FormField[]>(() =>
  (['code', 'name', 'description', 'permission'] as FormField[]).filter((field) =>
    Boolean(fieldError(field)),
  ),
)
const focusField = (field: string) => document.getElementById(`role-${field}`)?.focus()
const formErrorTitle = computed(() =>
  t(
    props.bindingProgress
      ? props.role
        ? 'roleForm.errorTitleSync'
        : 'roleForm.errorTitleBind'
      : 'roleForm.errorTitleSave',
  ),
)
const permissionHelp = computed(() => {
  if (props.bindingProgress) {
    return props.role
      ? t('roleForm.progressSyncHelp', { count: props.bindingProgress.total })
      : t('roleForm.progressBindHelp', { count: props.bindingProgress.total })
  }
  return props.role
    ? t('roleForm.permissionHelpEdit', { scope: scopeLabel.value })
    : t('roleForm.permissionHelpCreate', { scope: scopeLabel.value })
})
const formNote = computed(() => {
  if (props.bindingProgress) {
    return t(props.role ? 'roleForm.noteSync' : 'roleForm.noteBind')
  }
  if (props.role) return t('roleForm.noteRevoke')
  return t('roleForm.noteCreate', { scope: scopeLabel.value })
})
const submitLabel = computed(() =>
  props.bindingProgress
    ? t(props.role ? 'roleForm.retrySync' : 'roleForm.retryBind')
    : t(props.role ? 'roleForm.save' : 'roleForm.create'),
)
const submitDisabled = computed(
  () => props.pending || (!props.bindingProgress && permissionDataUnavailable.value),
)

watch(
  () => props.codeConflict,
  async (value) => {
    if (value) {
      await nextTick()
      focusField('code')
    }
  },
)
const validate = (field: 'code' | 'name' | 'description') => {
  if (field === 'code') {
    errors.code = props.role ? '' : validateRoleCode(model.code) ? 'validation.roleCode' : ''
  } else if (field === 'name') {
    errors.name = validateRoleName(model.name) ? 'validation.roleName' : ''
  } else {
    errors.description = validateRoleDescription(model.description)
      ? 'validation.roleDescription'
      : ''
  }
}
const validatePermissions = () => {
  if (props.bindingProgress) {
    errors.permission = ''
    return
  }
  if (props.permissionsLoading) errors.permission = 'roleForm.permissionLoadingError'
  else if (props.permissionsError) errors.permission = 'roleForm.permissionLoadError'
  else if (props.role && props.boundPermissionsLoading)
    errors.permission = 'roleForm.boundPermissionLoadingError'
  else if (props.role && props.boundPermissionsError)
    errors.permission = 'roleForm.boundPermissionLoadError'
  else if (!props.permissions.length) errors.permission = 'roleForm.noPermissionsError'
  else if (!props.role && !selectedPermissionCodes.value.length)
    errors.permission = 'roleForm.selectPermissionError'
  else errors.permission = ''
}
watch(
  () => [
    props.permissionsLoading,
    props.permissionsError,
    props.permissions.length,
    props.boundPermissionsLoading,
    props.boundPermissionsError,
  ],
  () => {
    if (errors.permission && !props.bindingProgress) validatePermissions()
  },
)
watch(
  () => props.bindingProgress,
  (value) => {
    if (value) errors.permission = ''
  },
)
const handleSubmit = async () => {
  if (props.pending) return
  submitted.value = true
  validate('code')
  validate('name')
  validate('description')
  validatePermissions()
  if (invalidFields.value.length) {
    await nextTick()
    if (invalidFields.value.length > 1) summary.value?.focus()
    else focusField(invalidFields.value[0]!)
    return
  }
  submittedCode.value = normalizeRoleCode(model.code)
  emit('submit', {
    ...model,
    permissionCodes: selectedPermissionCodes.value,
  })
}
</script>

<template>
  <NAlert
    v-if="error && !codeConflict"
    type="error"
    :title="formErrorTitle"
    class="form-error"
    role="alert"
  >
    {{ error }}
  </NAlert>
  <div
    v-if="submitted && invalidFields.length > 1"
    ref="summary"
    class="error-summary"
    tabindex="-1"
    :aria-label="t('common.fixFormErrors')"
  >
    <p>{{ t('common.fixFollowing') }}</p>
    <ul>
      <li v-for="field in invalidFields" :key="field">
        <a :href="`#role-${field}`" @click.prevent="focusField(field)">{{ fieldError(field) }}</a>
      </li>
    </ul>
  </div>
  <NForm novalidate :disabled="pending" :aria-busy="pending" @submit.prevent="handleSubmit">
    <NFormItem
      :label="t('roleForm.codeLabel')"
      :required="!role"
      :label-props="{ for: 'role-code' }"
      :validation-status="codeError ? 'error' : undefined"
    >
      <div class="control-ripple input-ripple-field" :class="{ 'is-error': Boolean(codeError) }">
        <NInput
          v-model:value="model.code"
          :disabled="Boolean(role) || fieldsDisabled"
          :placeholder="
            scope === 'tenant'
              ? t('roleForm.codePlaceholderTenant')
              : t('roleForm.codePlaceholderPlatform')
          "
          :input-props="{
            id: 'role-code',
            'aria-label': t('roleForm.codeLabel'),
            required: !role,
            'aria-invalid': Boolean(codeError),
            'aria-describedby': codeError ? 'role-code-error' : 'role-code-help',
            autocomplete: 'off',
            autocapitalize: 'none',
            spellcheck: false,
          }"
          @blur="validate('code')"
          @update:value="errors.code = ''"
        />
      </div>
      <template #feedback>
        <span v-if="codeError" id="role-code-error">{{ codeError }}</span>
        <span v-else id="role-code-help">
          {{ role ? t('roleForm.codeHelpEdit') : t('roleForm.codeHelpCreate') }}
        </span>
      </template>
    </NFormItem>
    <NFormItem
      :label="t('roleForm.nameLabel')"
      required
      :label-props="{ for: 'role-name' }"
      :validation-status="nameError ? 'error' : undefined"
    >
      <div class="control-ripple input-ripple-field" :class="{ 'is-error': Boolean(nameError) }">
        <NInput
          v-model:value="model.name"
          :disabled="fieldsDisabled"
          :placeholder="
            scope === 'tenant'
              ? t('roleForm.namePlaceholderTenant')
              : t('roleForm.namePlaceholderPlatform')
          "
          :input-props="{
            id: 'role-name',
            'aria-label': t('roleForm.nameLabel'),
            required: true,
            'aria-invalid': Boolean(nameError),
            'aria-describedby': nameError ? 'role-name-error' : 'role-name-help',
            autocomplete: 'off',
          }"
          @blur="validate('name')"
          @update:value="errors.name = ''"
        />
      </div>
      <template #feedback>
        <span v-if="nameError" id="role-name-error">{{ nameError }}</span>
        <span v-else id="role-name-help">{{ t('roleForm.nameHelp') }}</span>
      </template>
    </NFormItem>
    <NFormItem
      :label="t('roleForm.descriptionLabel')"
      :label-props="{ for: 'role-description' }"
      :validation-status="descriptionError ? 'error' : undefined"
    >
      <div
        class="control-ripple input-ripple-field"
        :class="{ 'is-error': Boolean(descriptionError) }"
      >
        <NInput
          v-model:value="model.description"
          type="textarea"
          :disabled="fieldsDisabled"
          :autosize="{ minRows: 3, maxRows: 6 }"
          :placeholder="t('roleForm.descriptionPlaceholder')"
          :input-props="{
            id: 'role-description',
            'aria-label': t('roleForm.descriptionLabel'),
            'aria-invalid': Boolean(descriptionError),
            'aria-describedby': descriptionError
              ? 'role-description-error'
              : 'role-description-help',
            autocomplete: 'off',
          }"
          @blur="validate('description')"
          @update:value="errors.description = ''"
        />
      </div>
      <template #feedback>
        <span v-if="descriptionError" id="role-description-error">
          {{ descriptionError }}
        </span>
        <span v-else id="role-description-help">{{ t('roleForm.descriptionHelp') }}</span>
      </template>
    </NFormItem>
    <NFormItem
      :label="role ? t('roleForm.permissionsLabelEdit') : t('roleForm.permissionsLabelCreate')"
      :required="!role"
      :validation-status="permissionError ? 'error' : undefined"
    >
      <div
        id="role-permission"
        class="permission-field"
        role="group"
        :aria-label="
          role ? t('roleForm.permissionsLabelEdit') : t('roleForm.permissionsLabelCreate')
        "
        :aria-required="role ? undefined : 'true'"
        :aria-invalid="Boolean(permissionError)"
        :aria-describedby="permissionError ? 'role-permission-error' : 'role-permission-help'"
        tabindex="-1"
      >
        <div
          v-if="permissionsLoading || (Boolean(role) && boundPermissionsLoading)"
          class="permission-loading"
          role="status"
        >
          <p>
            {{
              role ? t('roleForm.permissionsLoadingEdit') : t('roleForm.permissionsLoadingCreate')
            }}
          </p>
          <NSkeleton text :repeat="3" />
        </div>
        <NAlert
          v-else-if="permissionsError"
          type="error"
          :title="t('roleForm.permissionsLoadFailed')"
          role="alert"
          class="permission-alert"
        >
          <p>{{ permissionsError }}</p>
          <NButton attr-type="button" :disabled="fieldsDisabled" @click="emit('retryPermissions')">
            {{ t('roleForm.retryPermissions') }}
          </NButton>
        </NAlert>
        <NAlert
          v-else-if="role && boundPermissionsError"
          type="error"
          :title="t('roleForm.boundPermissionsLoadFailed')"
          role="alert"
          class="permission-alert"
        >
          <p>{{ boundPermissionsError }}</p>
          <NButton attr-type="button" :disabled="fieldsDisabled" @click="emit('retryPermissions')">
            {{ t('roleForm.retryPermissions') }}
          </NButton>
        </NAlert>
        <NAlert
          v-else-if="!permissions.length"
          type="warning"
          :title="role ? t('roleForm.noPermissionsEdit') : t('roleForm.noPermissionsCreate')"
          class="permission-alert"
        >
          <p>
            {{
              role
                ? t('roleForm.noPermissionsEditDescription', { scope: scopeLabel })
                : t('roleForm.noPermissionsCreateDescription', { scope: scopeLabel })
            }}
          </p>
          <NButton attr-type="button" :disabled="fieldsDisabled" @click="emit('retryPermissions')">
            {{ t('roleForm.reloadPermissions') }}
          </NButton>
        </NAlert>
        <template v-else>
          <div class="permission-tree-shell">
            <NTree
              checkable
              cascade
              check-on-click
              default-expand-all
              :selectable="false"
              :expand-on-click="false"
              :data="permissionTreeData"
              :checked-keys="checkedKeys"
              :disabled="fieldsDisabled"
              :render-label="renderPermissionLabel"
              :node-props="permissionNodeProps"
              role="tree"
              :aria-label="t('roleForm.permissionsTreeAria')"
              @update:checked-keys="handleCheckedKeys"
            />
          </div>
          <p class="permission-summary" aria-live="polite">
            {{ t('roleForm.selectedCount', { count: selectedPermissionCodes.length }) }}
          </p>
        </template>
      </div>
      <template #feedback>
        <span v-if="permissionError" id="role-permission-error">{{ permissionError }}</span>
        <span v-else id="role-permission-help">{{ permissionHelp }}</span>
      </template>
    </NFormItem>
    <p class="muted form-note">{{ formNote }}</p>
    <div class="button-row form-actions">
      <NButton attr-type="button" :disabled="pending" @click="emit('cancel')">
        {{ t('common.cancel') }}
      </NButton>
      <NButton type="primary" attr-type="submit" :loading="pending" :disabled="submitDisabled">
        {{ submitLabel }}
      </NButton>
    </div>
  </NForm>
</template>

<style scoped>
.form-error,
.error-summary {
  margin-bottom: 12px;
  overflow-wrap: anywhere;
}
.error-summary {
  padding: 16px;
  color: var(--color-danger);
  border: 1px solid var(--color-danger);
  border-radius: var(--radius-card, 8px);
}
.error-summary a {
  color: inherit;
}
.error-summary ul {
  padding-left: 20px;
  margin-bottom: 0;
}
.form-actions {
  justify-content: flex-end;
  margin-top: 16px;
}
.form-actions :deep(.n-button) {
  min-height: var(--control-height);
}
.permission-field {
  display: grid;
  gap: 8px;
  width: 100%;
  min-width: 0;
}
.permission-field:focus-visible {
  outline: 2px solid var(--color-focus-ring);
  outline-offset: 2px;
}
.permission-loading {
  display: grid;
  gap: 8px;
  color: var(--color-text-muted);
}
.permission-loading p,
.permission-alert p {
  margin-bottom: 8px;
}
.permission-alert {
  overflow-wrap: anywhere;
}
.permission-tree-shell {
  max-height: min(260px, 32vh);
  padding: 8px;
  overflow: auto;
  border: 1px solid var(--color-divider);
  border-radius: var(--radius-card, 8px);
  background: var(--color-surface);
}
.permission-tree-shell :deep(.n-tree-node-content__text) {
  min-width: 0;
}
.permission-group-label,
.permission-leaf-label {
  display: inline-flex;
  flex-wrap: wrap;
  gap: 6px;
  align-items: baseline;
  min-width: 0;
}
.permission-group-label {
  font-weight: 600;
}
.permission-group-label code,
.permission-leaf-label code {
  font-size: 11px;
  color: var(--color-text-muted);
  overflow-wrap: anywhere;
}
.permission-summary {
  margin: 0;
  font-size: 12px;
  color: var(--color-text-muted);
}
.form-note {
  font-size: 12px;
}
</style>
