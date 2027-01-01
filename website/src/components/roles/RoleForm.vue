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
const resourceLabels: Record<string, string> = {
  'platform:user': '平台用户',
  'platform:credential': '用户凭据',
  'platform:tenant': '租户管理',
  'platform:resource': '资源目录',
  'platform:permission': '权限与授权',
  'platform:role': '平台角色',
  'iam:member': '租户成员',
  'iam:permission': '租户权限',
  'iam:role': '租户角色',
}
const actionOrder = ['read', 'create', 'update', 'write', 'grant', 'revoke', 'delete', 'assign']
const actionLabels: Record<string, string> = {
  read: '查看',
  create: '创建',
  update: '更新',
  write: '写入',
  grant: '授予',
  revoke: '撤销',
  delete: '删除',
  assign: '分配',
}
const resourceLabel = (code: string) => resourceLabels[code] ?? code
const actionLabel = (action: string) => actionLabels[action] ?? action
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
const errors = reactive({ code: '', name: '', description: '', permission: '' })
const checkedKeys = ref<Array<string | number>>([])
const permissionSelectionInitialized = ref<string | null>(null)
const scopeLabel = computed(() => (props.scope === 'tenant' ? '租户' : '平台'))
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
        label: `${resourceLabel(resourceCode)}（${resourceCode}）`,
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
      'aria-label': `${resourceLabel(node.resourceCode ?? '')}，${children.length} 项权限`,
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
    ? '该角色编码已存在，请使用其他编码。'
    : '',
)
const codeError = computed(() => errors.code || codeConflictMessage.value)
const fieldError = (field: FormField) =>
  field === 'permission' ? errors.permission : field === 'code' ? codeError.value : errors[field]
const invalidFields = computed<FormField[]>(() =>
  (['code', 'name', 'description', 'permission'] as FormField[]).filter((field) =>
    Boolean(fieldError(field)),
  ),
)
const focusField = (field: string) => document.getElementById(`role-${field}`)?.focus()
const formErrorTitle = computed(() =>
  props.bindingProgress ? (props.role ? '权限同步未完成' : '权限绑定未完成') : '保存未完成',
)
const permissionHelp = computed(() => {
  if (props.bindingProgress) {
    return props.role
      ? `角色信息已更新，${props.bindingProgress.total} 项权限尚未完成同步；请重试同步权限。`
      : `角色已创建，${props.bindingProgress.total} 项权限尚未完成绑定；关闭弹窗不会删除角色，请重试完成绑定。`
  }
  return props.role
    ? `勾选要绑定到该角色的${scopeLabel.value}权限，支持按资源整组勾选；取消全部勾选并保存将撤销全部权限。`
    : `选择要绑定到该角色的${scopeLabel.value}权限，支持按资源整组勾选。`
})
const formNote = computed(() => {
  if (props.bindingProgress) {
    return props.role
      ? '角色资料已更新，关闭弹窗不会回滚已保存的资料。'
      : '角色已创建并保持启用，关闭弹窗不会删除该角色。'
  }
  return props.role
    ? '取消全部权限并保存，将撤销该角色当前绑定的全部权限。'
    : `新角色创建后默认启用，并将绑定到所选的${scopeLabel.value}权限。`
})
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
  errors[field] =
    field === 'code'
      ? props.role
        ? ''
        : validateRoleCode(model.code)
      : field === 'name'
        ? validateRoleName(model.name)
        : validateRoleDescription(model.description)
}
const validatePermissions = () => {
  if (props.bindingProgress) {
    errors.permission = ''
    return
  }
  if (props.permissionsLoading) errors.permission = '权限列表仍在加载，请稍后重试。'
  else if (props.permissionsError) errors.permission = '权限列表加载失败，请重新加载后重试。'
  else if (props.role && props.boundPermissionsLoading)
    errors.permission = '当前已绑定权限仍在加载，请稍后重试。'
  else if (props.role && props.boundPermissionsError)
    errors.permission = '当前已绑定权限加载失败，请重新加载后重试。'
  else if (!props.permissions.length) errors.permission = '当前没有可绑定的权限。'
  else if (!props.role && !selectedPermissionCodes.value.length)
    errors.permission = '请至少选择一个权限。'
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
    aria-label="请修正表单错误"
  >
    <p>请修正以下内容：</p>
    <ul>
      <li v-for="field in invalidFields" :key="field">
        <a :href="`#role-${field}`" @click.prevent="focusField(field)">{{ fieldError(field) }}</a>
      </li>
    </ul>
  </div>
  <NForm novalidate :disabled="pending" :aria-busy="pending" @submit.prevent="handleSubmit">
    <NFormItem
      label="角色编码"
      :required="!role"
      :label-props="{ for: 'role-code' }"
      :validation-status="codeError ? 'error' : undefined"
    >
      <div class="control-ripple input-ripple-field" :class="{ 'is-error': Boolean(codeError) }">
        <NInput
          v-model:value="model.code"
          :disabled="Boolean(role) || fieldsDisabled"
          :placeholder="scope === 'tenant' ? '例如：tenant.operator' : '例如：platform.auditor'"
          :input-props="{
            id: 'role-code',
            'aria-label': '角色编码',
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
          {{
            role
              ? '角色编码创建后不可修改。'
              : '3–64 位字母、数字、点、下划线或连字符，以字母或数字开头；大写字母自动转为小写。'
          }}
        </span>
      </template>
    </NFormItem>
    <NFormItem
      label="角色名称"
      required
      :label-props="{ for: 'role-name' }"
      :validation-status="errors.name ? 'error' : undefined"
    >
      <div class="control-ripple input-ripple-field" :class="{ 'is-error': Boolean(errors.name) }">
        <NInput
          v-model:value="model.name"
          :disabled="fieldsDisabled"
          :placeholder="scope === 'tenant' ? '例如：租户运营员' : '例如：平台审计员'"
          :input-props="{
            id: 'role-name',
            'aria-label': '角色名称',
            required: true,
            'aria-invalid': Boolean(errors.name),
            'aria-describedby': errors.name ? 'role-name-error' : 'role-name-help',
            autocomplete: 'off',
          }"
          @blur="validate('name')"
          @update:value="errors.name = ''"
        />
      </div>
      <template #feedback>
        <span v-if="errors.name" id="role-name-error">{{ errors.name }}</span>
        <span v-else id="role-name-help">1–128 个字符，用于在列表与分配中识别角色。</span>
      </template>
    </NFormItem>
    <NFormItem
      label="角色描述"
      :label-props="{ for: 'role-description' }"
      :validation-status="errors.description ? 'error' : undefined"
    >
      <div
        class="control-ripple input-ripple-field"
        :class="{ 'is-error': Boolean(errors.description) }"
      >
        <NInput
          v-model:value="model.description"
          type="textarea"
          :disabled="fieldsDisabled"
          :autosize="{ minRows: 3, maxRows: 6 }"
          placeholder="可选，说明角色的用途或适用范围"
          :input-props="{
            id: 'role-description',
            'aria-label': '角色描述',
            'aria-invalid': Boolean(errors.description),
            'aria-describedby': errors.description
              ? 'role-description-error'
              : 'role-description-help',
            autocomplete: 'off',
          }"
          @blur="validate('description')"
          @update:value="errors.description = ''"
        />
      </div>
      <template #feedback>
        <span v-if="errors.description" id="role-description-error">
          {{ errors.description }}
        </span>
        <span v-else id="role-description-help">可选，最多 512 个字符；留空则不设置描述。</span>
      </template>
    </NFormItem>
    <NFormItem
      :label="role ? '角色权限' : '绑定权限'"
      :required="!role"
      :validation-status="errors.permission ? 'error' : undefined"
    >
      <div
        id="role-permission"
        class="permission-field"
        role="group"
        :aria-label="role ? '角色权限' : '绑定权限'"
        :aria-required="role ? undefined : 'true'"
        :aria-invalid="Boolean(errors.permission)"
        :aria-describedby="errors.permission ? 'role-permission-error' : 'role-permission-help'"
        tabindex="-1"
      >
        <div
          v-if="permissionsLoading || (Boolean(role) && boundPermissionsLoading)"
          class="permission-loading"
          role="status"
        >
          <p>{{ role ? '正在加载权限数据…' : '正在加载可分配权限…' }}</p>
          <NSkeleton text :repeat="3" />
        </div>
        <NAlert
          v-else-if="permissionsError"
          type="error"
          title="权限列表加载失败"
          role="alert"
          class="permission-alert"
        >
          <p>{{ permissionsError }}</p>
          <NButton attr-type="button" :disabled="fieldsDisabled" @click="emit('retryPermissions')">
            重试加载权限
          </NButton>
        </NAlert>
        <NAlert
          v-else-if="role && boundPermissionsError"
          type="error"
          title="已绑定权限加载失败"
          role="alert"
          class="permission-alert"
        >
          <p>{{ boundPermissionsError }}</p>
          <NButton attr-type="button" :disabled="fieldsDisabled" @click="emit('retryPermissions')">
            重试加载权限
          </NButton>
        </NAlert>
        <NAlert
          v-else-if="!permissions.length"
          type="warning"
          :title="role ? '暂无可分配权限' : '暂无可绑定权限'"
          class="permission-alert"
        >
          <p>
            {{
              role
                ? `当前账号没有可访问的${scopeLabel}权限，暂时无法调整角色权限。`
                : `当前账号没有可访问的${scopeLabel}权限，暂时无法创建角色。`
            }}
          </p>
          <NButton attr-type="button" :disabled="fieldsDisabled" @click="emit('retryPermissions')">
            重新加载权限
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
              aria-label="可分配权限"
              @update:checked-keys="handleCheckedKeys"
            />
          </div>
          <p class="permission-summary" aria-live="polite">
            已选择 {{ selectedPermissionCodes.length }} 项权限
          </p>
        </template>
      </div>
      <template #feedback>
        <span v-if="errors.permission" id="role-permission-error">{{ errors.permission }}</span>
        <span v-else id="role-permission-help">{{ permissionHelp }}</span>
      </template>
    </NFormItem>
    <p class="muted form-note">{{ formNote }}</p>
    <div class="button-row form-actions">
      <NButton attr-type="button" :disabled="pending" @click="emit('cancel')">取消</NButton>
      <NButton type="primary" attr-type="submit" :loading="pending" :disabled="submitDisabled">
        {{
          bindingProgress
            ? role
              ? '重试同步权限'
              : '重试绑定权限'
            : role
              ? '保存修改'
              : '创建角色'
        }}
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
