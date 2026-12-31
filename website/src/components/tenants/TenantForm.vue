<script setup lang="ts">
import { computed, nextTick, reactive, ref, watch } from 'vue'
import { NAlert, NButton, NForm, NFormItem, NInput } from 'naive-ui'
import { validateTenantCode, validateTenantName } from '@/types/tenant'
import type { Tenant, TenantInput } from '@/types/tenant'

const props = defineProps<{
  tenant: Tenant | null
  pending: boolean
  error: string
  codeConflict: boolean
}>()
const emit = defineEmits<{ submit: [input: TenantInput]; cancel: [] }>()
const model = reactive<TenantInput>({
  code: props.tenant?.code ?? '',
  name: props.tenant?.name ?? '',
})
const errors = reactive({ code: '', name: '' })
const summary = ref<HTMLElement>()
const submitted = ref(false)
const submittedCode = ref('')
const conflict = computed(() =>
  props.codeConflict && submittedCode.value === model.code
    ? '该租户编码已存在，请使用其他编码。'
    : '',
)
const codeError = computed(() => errors.code || conflict.value)
const invalidFields = computed(() =>
  (['code', 'name'] as const).filter((field) => (field === 'code' ? codeError.value : errors.name)),
)
const focusField = (field: string) => document.getElementById(`tenant-${field}`)?.focus()
watch(
  () => props.codeConflict,
  async (value) => {
    if (value) {
      await nextTick()
      focusField('code')
    }
  },
)
const validate = (field: 'code' | 'name') => {
  errors[field] =
    field === 'code'
      ? props.tenant
        ? ''
        : validateTenantCode(model.code)
      : validateTenantName(model.name)
}
const handleSubmit = async () => {
  if (props.pending) return
  submitted.value = true
  validate('code')
  validate('name')
  if (errors.code || errors.name) {
    await nextTick()
    if (invalidFields.value.length > 1) summary.value?.focus()
    else focusField(invalidFields.value[0]!)
    return
  }
  submittedCode.value = model.code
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
        <a :href="`#tenant-${field}`" @click.prevent="focusField(field)">
          {{ field === 'code' ? codeError : errors.name }}
        </a>
      </li>
    </ul>
  </div>
  <NForm novalidate :disabled="pending" :aria-busy="pending" @submit.prevent="handleSubmit">
    <NFormItem
      label="租户编码"
      :required="!tenant"
      :label-props="{ for: 'tenant-code' }"
      :validation-status="codeError ? 'error' : undefined"
    >
      <div class="control-ripple input-ripple-field" :class="{ 'is-error': Boolean(codeError) }">
        <NInput
          v-model:value="model.code"
          :disabled="Boolean(tenant) || pending"
          placeholder="例如：acme-team"
          :input-props="{
            id: 'tenant-code',
            'aria-label': '租户编码',
            required: !tenant,
            'aria-invalid': Boolean(codeError),
            'aria-describedby': codeError ? 'tenant-code-error' : 'tenant-code-help',
            autocomplete: 'off',
            autocapitalize: 'none',
            spellcheck: false,
          }"
          @blur="validate('code')"
          @update:value="errors.code = ''"
        />
      </div>
      <template #feedback>
        <span v-if="codeError" id="tenant-code-error">{{ codeError }}</span>
        <span v-else id="tenant-code-help">
          {{
            tenant
              ? '编码创建后不可修改。'
              : '3–64 位字母、数字、点、下划线或连字符，大写字母自动转为小写。'
          }}
        </span>
      </template>
    </NFormItem>
    <NFormItem
      label="租户名称"
      required
      :label-props="{ for: 'tenant-name' }"
      :validation-status="errors.name ? 'error' : undefined"
    >
      <div class="control-ripple input-ripple-field" :class="{ 'is-error': Boolean(errors.name) }">
        <NInput
          v-model:value="model.name"
          placeholder="输入租户名称"
          :input-props="{
            id: 'tenant-name',
            'aria-label': '租户名称',
            required: true,
            'aria-invalid': Boolean(errors.name),
            'aria-describedby': errors.name ? 'tenant-name-error' : 'tenant-name-help',
            autocomplete: 'off',
          }"
          @blur="validate('name')"
          @update:value="errors.name = ''"
        />
      </div>
      <template #feedback>
        <span v-if="errors.name" id="tenant-name-error">{{ errors.name }}</span>
        <span v-else id="tenant-name-help">去除首尾空白后，支持 1–128 个字符。</span>
      </template>
    </NFormItem>
    <p v-if="!tenant" class="muted form-note">新租户创建后默认启用。</p>
    <div class="button-row form-actions">
      <NButton attr-type="button" :disabled="pending" @click="emit('cancel')">取消</NButton>
      <NButton type="primary" attr-type="submit" :loading="pending" :disabled="pending">
        {{ tenant ? '保存修改' : '创建租户' }}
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
