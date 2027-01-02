<script setup lang="ts">
import { computed, nextTick, reactive, ref, watch } from 'vue'
import { NAlert, NButton, NForm, NFormItem, NInput } from 'naive-ui'
import { validateTenantCode, validateTenantName } from '@/types/tenant'
import type { Tenant, TenantInput } from '@/types/tenant'
import { t } from '@/i18n'
import type { MessageKey } from '@/i18n'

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
const errors = reactive<{ code: MessageKey | ''; name: MessageKey | '' }>({
  code: '',
  name: '',
})
const summary = ref<HTMLElement>()
const submitted = ref(false)
const submittedCode = ref('')
const conflict = computed(() =>
  props.codeConflict && submittedCode.value === model.code ? t('tenantForm.codeConflict') : '',
)
const codeError = computed(() => (errors.code ? t(errors.code) : '') || conflict.value)
const nameError = computed(() => (errors.name ? t(errors.name) : ''))
const fieldError = (field: 'name' | 'code') =>
  field === 'code' ? codeError.value : nameError.value
const invalidFields = computed(() =>
  (['code', 'name'] as const).filter((field) => Boolean(fieldError(field))),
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
  if (field === 'code') {
    errors.code = props.tenant ? '' : validateTenantCode(model.code) ? 'validation.tenantCode' : ''
  } else {
    errors.name = validateTenantName(model.name) ? 'validation.tenantName' : ''
  }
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
    :title="t('tenantForm.errorTitle')"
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
        <a :href="`#tenant-${field}`" @click.prevent="focusField(field)">
          {{ fieldError(field) }}
        </a>
      </li>
    </ul>
  </div>
  <NForm novalidate :disabled="pending" :aria-busy="pending" @submit.prevent="handleSubmit">
    <NFormItem
      :label="t('tenantForm.codeLabel')"
      :required="!tenant"
      :label-props="{ for: 'tenant-code' }"
      :validation-status="codeError ? 'error' : undefined"
    >
      <div class="control-ripple input-ripple-field" :class="{ 'is-error': Boolean(codeError) }">
        <NInput
          v-model:value="model.code"
          :disabled="Boolean(tenant) || pending"
          :placeholder="t('tenantForm.codePlaceholder')"
          :input-props="{
            id: 'tenant-code',
            'aria-label': t('tenantForm.codeLabel'),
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
          {{ tenant ? t('tenantForm.codeHelpEdit') : t('tenantForm.codeHelpCreate') }}
        </span>
      </template>
    </NFormItem>
    <NFormItem
      :label="t('tenantForm.nameLabel')"
      required
      :label-props="{ for: 'tenant-name' }"
      :validation-status="errors.name ? 'error' : undefined"
    >
      <div class="control-ripple input-ripple-field" :class="{ 'is-error': Boolean(nameError) }">
        <NInput
          v-model:value="model.name"
          :placeholder="t('tenantForm.namePlaceholder')"
          :input-props="{
            id: 'tenant-name',
            'aria-label': t('tenantForm.nameLabel'),
            required: true,
            'aria-invalid': Boolean(nameError),
            'aria-describedby': nameError ? 'tenant-name-error' : 'tenant-name-help',
            autocomplete: 'off',
          }"
          @blur="validate('name')"
          @update:value="errors.name = ''"
        />
      </div>
      <template #feedback>
        <span v-if="nameError" id="tenant-name-error">{{ nameError }}</span>
        <span v-else id="tenant-name-help">{{ t('tenantForm.nameHelp') }}</span>
      </template>
    </NFormItem>
    <p v-if="!tenant" class="muted form-note">{{ t('tenantForm.note') }}</p>
    <div class="button-row form-actions">
      <NButton attr-type="button" :disabled="pending" @click="emit('cancel')">
        {{ t('common.cancel') }}
      </NButton>
      <NButton type="primary" attr-type="submit" :loading="pending" :disabled="pending">
        {{ tenant ? t('tenantForm.save') : t('tenantForm.create') }}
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
