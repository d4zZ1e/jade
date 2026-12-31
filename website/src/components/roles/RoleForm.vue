<script setup lang="ts">
import { computed, nextTick, reactive, ref, watch } from 'vue'
import { NAlert, NButton, NForm, NFormItem, NInput } from 'naive-ui'
import {
  normalizeRoleCode,
  validateRoleCode,
  validateRoleDescription,
  validateRoleName,
} from '@/types/role'
import type { Role, RoleInput } from '@/types/role'

const props = defineProps<{
  role: Role | null
  pending: boolean
  error: string
  codeConflict: boolean
}>()
const emit = defineEmits<{ submit: [input: RoleInput]; cancel: [] }>()
const model = reactive<RoleInput>({
  code: props.role?.code ?? '',
  name: props.role?.name ?? '',
  description: props.role?.description ?? '',
})
const errors = reactive({ code: '', name: '', description: '' })
const summary = ref<HTMLElement>()
const submitted = ref(false)
const submittedCode = ref('')
const codeConflictMessage = computed(() =>
  props.codeConflict && submittedCode.value === normalizeRoleCode(model.code)
    ? '该角色编码已存在，请使用其他编码。'
    : '',
)
const codeError = computed(() => errors.code || codeConflictMessage.value)
const fieldError = (field: 'code' | 'name' | 'description') =>
  field === 'code' ? codeError.value : errors[field]
const invalidFields = computed(() =>
  (['code', 'name', 'description'] as const).filter((field) => Boolean(fieldError(field))),
)
const focusField = (field: string) => document.getElementById(`role-${field}`)?.focus()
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
const handleSubmit = async () => {
  if (props.pending) return
  submitted.value = true
  validate('code')
  validate('name')
  validate('description')
  if (errors.code || errors.name || errors.description) {
    await nextTick()
    if (invalidFields.value.length > 1) summary.value?.focus()
    else focusField(invalidFields.value[0]!)
    return
  }
  submittedCode.value = normalizeRoleCode(model.code)
  emit('submit', { ...model })
}
</script>

<template>
  <NAlert
    v-if="error && !codeConflict"
    type="error"
    title="保存未完成"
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
          :disabled="Boolean(role) || pending"
          placeholder="例如：platform.auditor"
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
          :disabled="pending"
          placeholder="例如：平台审计员"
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
          :disabled="pending"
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
    <p v-if="!role" class="muted form-note">新角色创建后默认启用，不包含任何权限授予。</p>
    <div class="button-row form-actions">
      <NButton attr-type="button" :disabled="pending" @click="emit('cancel')">取消</NButton>
      <NButton type="primary" attr-type="submit" :loading="pending" :disabled="pending">
        {{ role ? '保存修改' : '创建角色' }}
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
.form-note {
  font-size: 12px;
}
</style>
