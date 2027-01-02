<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, reactive, ref } from 'vue'
import { NButton, NForm, NFormItem, NInput, useMessage } from 'naive-ui'
import type { FormInst, FormRules } from 'naive-ui'
import AppIcon from '@/components/AppIcon.vue'
import { useAuthStore } from '@/stores/auth'
import { t } from '@/i18n'
import type { LoginCredentials, LoginField } from '@/types/login'

const emit = defineEmits<{ authenticated: [] }>()
const auth = useAuthStore()
const message = useMessage()
const form = ref<FormInst>()
const fields = ['username', 'password'] as const
const icons: Record<LoginField, string> = { username: 'user', password: 'lock' }
const labels = computed<Record<LoginField, string>>(() => ({
  username: t('login.username'),
  password: t('login.password'),
}))
const placeholders = computed<Record<LoginField, string>>(() => ({
  username: t('login.usernamePlaceholder'),
  password: t('login.passwordPlaceholder'),
}))
const model = reactive<LoginCredentials>({ username: '', password: '' })
const errors = reactive<Record<LoginField, string>>({ username: '', password: '' })
const busy = ref(false)
const showPassword = ref(false)
const result = ref('')
const failed = ref(false)
const blurAnnouncement = ref('')
const invalidFields = computed(() => fields.filter((field) => errors[field]))
const statusMessage = computed(() => (busy.value ? t('login.busy') : result.value))
let disposed = false
let controller: AbortController | undefined

const validateField = (field: LoginField, value: unknown) => {
  const text = typeof value === 'string' ? value : ''
  const message = (field === 'password' ? text : text.trim())
    ? ''
    : t(field === 'password' ? 'login.requiredPassword' : 'login.requiredUsername')
  errors[field] = message
  if (!busy.value)
    blurAnnouncement.value = message
      ? t('login.fieldAnnouncement', { field: labels.value[field], message })
      : ''
  return message ? new Error(message) : true
}
const rules: FormRules = Object.fromEntries(
  fields.map((field) => [
    field,
    {
      required: true,
      trigger: 'blur',
      validator: (_rule: unknown, value: unknown) => validateField(field, value),
    },
  ]),
)
const focusField = (field: LoginField) => document.getElementById(`login-${field}`)?.focus()
const togglePasswordVisibility = () => {
  showPassword.value = !showPassword.value
}

const handleSubmit = async () => {
  if (busy.value || disposed || !form.value) return
  busy.value = true
  result.value = ''
  failed.value = false
  blurAnnouncement.value = ''
  const current = new AbortController()
  controller = current
  let invalid = false
  try {
    try {
      await form.value.validate()
    } catch {
      invalid = true
      return
    }
    if (disposed || current.signal.aborted) return
    const authenticated = await auth.login(
      { username: model.username.trim(), password: model.password },
      current.signal,
    )
    if (authenticated && !disposed && !current.signal.aborted) {
      message.success(t('login.success'))
      model.password = ''
      showPassword.value = false
      emit('authenticated')
    }
  } catch (error) {
    if (!disposed && !current.signal.aborted) {
      failed.value = true
      result.value = error instanceof Error ? error.message : t('login.fallbackError')
    }
  } finally {
    if (!disposed && controller === current) {
      busy.value = false
      controller = undefined
      if (invalid) {
        await nextTick()
        if (!disposed && !busy.value && invalidFields.value[0]) focusField(invalidFields.value[0])
      }
    }
  }
}

onBeforeUnmount(() => {
  disposed = true
  controller?.abort()
  controller = undefined
})
</script>

<template>
  <div class="login-form-container">
    <p class="required-note">{{ t('login.formNote') }}</p>
    <NForm
      ref="form"
      :model="model"
      :rules="rules"
      :show-require-mark="false"
      :disabled="busy"
      :aria-busy="busy"
      :aria-label="t('login.formAria')"
      novalidate
      @submit.prevent="handleSubmit"
    >
      <NFormItem
        v-for="field in fields"
        :key="field"
        :label="labels[field]"
        :path="field"
        :label-props="{ for: `login-${field}` }"
      >
        <div
          class="control-ripple input-ripple-field"
          :class="{ 'is-error': Boolean(errors[field]) }"
        >
          <NInput
            v-model:value="model[field]"
            :type="field === 'password' && !showPassword ? 'password' : 'text'"
            :placeholder="placeholders[field]"
            :disabled="busy"
            size="large"
            :input-props="{
              id: `login-${field}`,
              required: true,
              autocomplete: field === 'password' ? 'current-password' : 'username',
              autocapitalize: 'none',
              spellcheck: false,
              'aria-invalid': Boolean(errors[field]),
              'aria-describedby': errors[field] ? `login-${field}-error` : undefined,
            }"
          >
            <template #prefix><AppIcon :name="icons[field]" :size="18" /></template>
            <template v-if="field === 'password'" #suffix>
              <button
                class="password-toggle control-ripple"
                type="button"
                :aria-label="showPassword ? t('login.hidePassword') : t('login.showPassword')"
                :aria-pressed="showPassword"
                :aria-controls="`login-${field}`"
                :disabled="busy"
                @mousedown.prevent
                @click="togglePasswordVisibility"
              >
                <AppIcon :name="showPassword ? 'eyeOff' : 'eye'" :size="18" />
              </button>
            </template>
          </NInput>
        </div>
        <template #feedback>
          <span v-if="errors[field]" :id="`login-${field}-error`">{{ errors[field] }}</span>
        </template>
      </NFormItem>
      <NButton
        class="login-submit"
        type="primary"
        size="large"
        attr-type="submit"
        :loading="busy"
        :disabled="busy"
        :aria-busy="busy"
        block
      >
        <span>{{ busy ? t('login.submitting') : t('login.submit') }}</span>
        <AppIcon v-if="!busy" name="arrow" :size="18" />
      </NButton>
    </NForm>
    <p class="login-status" :class="{ 'is-error': failed }" role="status" aria-atomic="true">
      {{ statusMessage }}
    </p>
    <p class="sr-only" aria-live="polite">{{ blurAnnouncement }}</p>
    <p class="session-note">{{ t('login.sessionNote') }}</p>
  </div>
</template>

<style scoped>
.required-note {
  color: var(--color-text-muted);
  font-size: 14px;
  margin-bottom: 20px;
}
.login-submit {
  margin-top: 8px;
  min-height: 48px;
  font-weight: 600;
}
.login-submit :deep(.n-button__content) {
  gap: 12px;
}
:deep(.n-input__prefix) {
  margin-right: 10px;
  color: var(--color-text-muted);
}
:deep(.n-input__suffix) {
  margin-left: 8px;
  color: var(--color-text-muted);
}
.password-toggle {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 32px;
  height: 32px;
  padding: 0;
  border: 0;
  border-radius: var(--radius-control, 8px);
  background: transparent;
  color: inherit;
}
.password-toggle:hover:not(:disabled) {
  color: var(--color-text);
}
.password-toggle:disabled {
  cursor: not-allowed;
  opacity: 0.5;
}
.login-status {
  min-height: 48px;
  margin-top: 16px;
  font-size: 14px;
  color: var(--color-text-muted);
  overflow-wrap: anywhere;
}
.login-status.is-error {
  color: var(--color-danger);
}
.session-note {
  font-size: 14px;
  color: var(--color-text-muted);
  padding-top: 20px;
  border-top: 1px solid var(--color-divider);
}
@media (pointer: coarse) {
  .password-toggle {
    width: 44px;
    height: 44px;
  }
}
</style>
