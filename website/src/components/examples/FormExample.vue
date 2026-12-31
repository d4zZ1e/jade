<script setup lang="ts">
import { computed, nextTick, reactive, ref } from 'vue'
import { NButton, NForm, NFormItem, NInput } from 'naive-ui'
import type { FormInst, FormRules } from 'naive-ui'
import { validateEmail, validateName } from './profile-validation'
import type { Profile, ProfileField } from './profile-validation'
import { useProfileSubmission } from '@/composables/useProfileSubmission'

const form = ref<FormInst>()
const summary = ref<HTMLElement>()
const model = reactive<Profile>({ name: '', email: '' })
const errors = reactive<Profile>({ name: '', email: '' })
const submitted = ref(false)
const validatingSubmission = ref(false)
const blurAnnouncement = ref('')
const submission = useProfileSubmission()
const { pending, result } = submission
const invalidFields = computed(() => (['name', 'email'] as const).filter((field) => errors[field]))
const labels: Record<ProfileField, string> = { name: '名称', email: '邮箱' }

const validateField = (field: ProfileField, value: unknown) => {
  const error = field === 'name' ? validateName(value) : validateEmail(value)
  errors[field] = error ?? ''
  if (!validatingSubmission.value)
    blurAnnouncement.value = error ? `${labels[field]}：${error}` : ''
  return error ? new Error(error) : true
}
const rules: FormRules = {
  name: {
    required: true,
    trigger: 'blur',
    validator: (_rule, value) => validateField('name', value),
  },
  email: {
    required: true,
    trigger: 'blur',
    validator: (_rule, value) => validateField('email', value),
  },
}
const focusField = (field: ProfileField) => document.getElementById(`profile-${field}`)?.focus()
const handleSubmit = async () => {
  if (validatingSubmission.value || pending.value) return
  submitted.value = true
  validatingSubmission.value = true
  result.value = ''
  try {
    await form.value?.validate()
    await submission.submit(model)
  } catch {
    await nextTick()
    if (invalidFields.value.length > 1) summary.value?.focus()
    else if (invalidFields.value[0]) focusField(invalidFields.value[0])
  } finally {
    validatingSubmission.value = false
  }
}
const resetForm = () => {
  if (pending.value || validatingSubmission.value) return
  model.name = ''
  model.email = ''
  errors.name = ''
  errors.email = ''
  submitted.value = false
  result.value = ''
  blurAnnouncement.value = ''
  form.value?.restoreValidation()
}
</script>

<template>
  <section class="panel" aria-labelledby="form-title">
    <div class="panel-header">
      <div>
        <h2 id="form-title">把每一次输入，妥善接住</h2>
        <p>体验字段校验与完整反馈。名称和邮箱均为必填。</p>
      </div>
      <span class="technology-label">Naive UI</span>
    </div>
    <div
      v-if="submitted && invalidFields.length > 1"
      ref="summary"
      class="error-summary"
      tabindex="-1"
      aria-labelledby="error-summary-title"
    >
      <h3 id="error-summary-title">请修正以下 {{ invalidFields.length }} 处内容</h3>
      <ul>
        <li v-for="field in invalidFields" :key="field">
          <a :href="`#profile-${field}`" @click.prevent="focusField(field)">
            {{ labels[field] }}：{{ errors[field] }}
          </a>
        </li>
      </ul>
    </div>
    <NForm ref="form" :model="model" :rules="rules" novalidate @submit.prevent="handleSubmit">
      <div class="form-fields">
        <div>
          <NFormItem label="名称" path="name" :label-props="{ for: 'profile-name' }">
            <div
              class="control-ripple input-ripple-field"
              :class="{ 'is-error': Boolean(errors.name) }"
            >
              <NInput
                v-model:value="model.name"
                placeholder="例如：Jade"
                :input-props="{
                  id: 'profile-name',
                  autocomplete: 'name',
                  required: true,
                  'aria-invalid': Boolean(errors.name),
                  'aria-describedby': errors.name ? 'profile-name-error' : 'profile-name-help',
                }"
              />
            </div>
            <template #feedback>
              <span v-if="errors.name" id="profile-name-error">{{ errors.name }}</span>
            </template>
          </NFormItem>
          <p id="profile-name-help" class="field-help">去除首尾空白后，支持 2–40 个字符。</p>
        </div>
        <div>
          <NFormItem label="邮箱" path="email" :label-props="{ for: 'profile-email' }">
            <div
              class="control-ripple input-ripple-field"
              :class="{ 'is-error': Boolean(errors.email) }"
            >
              <NInput
                v-model:value="model.email"
                placeholder="jade@example.com"
                :input-props="{
                  id: 'profile-email',
                  autocomplete: 'email',
                  inputmode: 'email',
                  required: true,
                  'aria-invalid': Boolean(errors.email),
                  'aria-describedby': errors.email ? 'profile-email-error' : 'profile-email-help',
                }"
              />
            </div>
            <template #feedback>
              <span v-if="errors.email" id="profile-email-error">{{ errors.email }}</span>
            </template>
          </NFormItem>
          <p id="profile-email-help" class="field-help">仅用于本地演示，不发送至任何服务。</p>
        </div>
      </div>
      <div class="button-row form-actions">
        <NButton
          type="primary"
          attr-type="submit"
          :loading="pending"
          :disabled="validatingSubmission || pending"
          :aria-busy="pending"
        >
          {{ pending ? '正在提交' : '提交示例' }}
        </NButton>
        <NButton
          attr-type="button"
          quaternary
          :disabled="pending || validatingSubmission"
          @click="resetForm"
        >
          重置表单
        </NButton>
      </div>
    </NForm>
    <p class="sr-only" aria-live="polite">{{ blurAnnouncement }}</p>
    <p v-if="result" role="status" class="form-result">{{ result }}</p>
  </section>
</template>

<style scoped>
.form-fields {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 24px;
}
.field-help {
  margin-top: 0;
  color: var(--color-text-muted);
  font-size: 12px;
}
.form-actions {
  margin-top: 24px;
}
.error-summary {
  padding: 16px;
  margin-bottom: 24px;
  border: 1px solid var(--color-danger);
  border-radius: var(--radius-card, 8px);
  color: var(--color-danger);
}
.error-summary ul {
  padding-left: 20px;
  margin-bottom: 0;
}
.error-summary a {
  color: var(--color-danger);
}
.form-result {
  margin-top: 16px;
  color: var(--color-primary);
}
@media (max-width: 767px) {
  .form-fields {
    grid-template-columns: 1fr;
  }
}
</style>
