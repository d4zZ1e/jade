<script setup lang="ts">
import { computed, nextTick, reactive, ref, watch } from 'vue'
import { NAlert, NButton, NForm, NFormItem, NInput } from 'naive-ui'
import {
  normalizeEmail,
  normalizeUsername,
  validateDisplayName,
  validateEmail,
  validateUsername,
} from '@/types/user'
import type { User, UserInput } from '@/types/user'
import { t } from '@/i18n'
import type { MessageKey } from '@/i18n'

const props = defineProps<{
  user: User | null
  pending: boolean
  error: string
  usernameConflict: boolean
  emailConflict: boolean
}>()
const emit = defineEmits<{ submit: [input: UserInput]; cancel: [] }>()
const model = reactive<UserInput>({
  username: props.user?.username ?? '',
  email: props.user?.email ?? '',
  display_name: props.user?.display_name ?? '',
})
const errors = reactive<{
  username: MessageKey | ''
  email: MessageKey | ''
  display_name: MessageKey | ''
}>({ username: '', email: '', display_name: '' })
const summary = ref<HTMLElement>()
const submitted = ref(false)
const submittedUsername = ref('')
const submittedEmail = ref('')
const usernameConflictMessage = computed(() =>
  props.usernameConflict && submittedUsername.value === normalizeUsername(model.username)
    ? t('userForm.usernameConflict')
    : '',
)
const emailConflictMessage = computed(() =>
  props.emailConflict && submittedEmail.value === normalizeEmail(model.email)
    ? t('userForm.emailConflict')
    : '',
)
const usernameError = computed(
  () => (errors.username ? t(errors.username) : '') || usernameConflictMessage.value,
)
const emailError = computed(
  () => (errors.email ? t(errors.email) : '') || emailConflictMessage.value,
)
const displayNameError = computed(() => (errors.display_name ? t(errors.display_name) : ''))
const fieldError = (field: 'username' | 'email' | 'display_name') => {
  if (field === 'username') return usernameError.value
  if (field === 'email') return emailError.value
  return displayNameError.value
}
const invalidFields = computed(() =>
  (['username', 'email', 'display_name'] as const).filter((field) => Boolean(fieldError(field))),
)
const focusField = (field: string) => document.getElementById(`user-${field}`)?.focus()
watch(
  () => props.usernameConflict,
  async (value) => {
    if (value) {
      await nextTick()
      focusField('username')
    }
  },
)
watch(
  () => props.emailConflict,
  async (value) => {
    if (value) {
      await nextTick()
      focusField('email')
    }
  },
)
const validate = (field: 'username' | 'email' | 'display_name') => {
  if (field === 'username') {
    errors.username = props.user
      ? ''
      : validateUsername(model.username)
        ? 'validation.username'
        : ''
  } else if (field === 'email') {
    errors.email = validateEmail(model.email) ? 'validation.email' : ''
  } else {
    errors.display_name = validateDisplayName(model.display_name) ? 'validation.displayName' : ''
  }
}
const handleSubmit = async () => {
  if (props.pending) return
  submitted.value = true
  validate('username')
  validate('email')
  validate('display_name')
  if (errors.username || errors.email || errors.display_name) {
    await nextTick()
    if (invalidFields.value.length > 1) summary.value?.focus()
    else focusField(invalidFields.value[0]!)
    return
  }
  submittedUsername.value = normalizeUsername(model.username)
  submittedEmail.value = normalizeEmail(model.email)
  emit('submit', { ...model })
}
</script>

<template>
  <NAlert
    v-if="error && !usernameConflict && !emailConflict"
    type="error"
    :title="t('userForm.errorTitle')"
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
        <a :href="`#user-${field}`" @click.prevent="focusField(field)">{{ fieldError(field) }}</a>
      </li>
    </ul>
  </div>
  <NForm novalidate :disabled="pending" :aria-busy="pending" @submit.prevent="handleSubmit">
    <NFormItem
      :label="t('userForm.usernameLabel')"
      :required="!user"
      :label-props="{ for: 'user-username' }"
      :validation-status="usernameError ? 'error' : undefined"
    >
      <div
        class="control-ripple input-ripple-field"
        :class="{ 'is-error': Boolean(usernameError) }"
      >
        <NInput
          v-model:value="model.username"
          :disabled="Boolean(user) || pending"
          :placeholder="t('userForm.usernamePlaceholder')"
          :input-props="{
            id: 'user-username',
            'aria-label': t('userForm.usernameLabel'),
            required: !user,
            'aria-invalid': Boolean(usernameError),
            'aria-describedby': usernameError ? 'user-username-error' : 'user-username-help',
            autocomplete: 'off',
            autocapitalize: 'none',
            spellcheck: false,
          }"
          @blur="validate('username')"
          @update:value="errors.username = ''"
        />
      </div>
      <template #feedback>
        <span v-if="usernameError" id="user-username-error">{{ usernameError }}</span>
        <span v-else id="user-username-help">
          {{ user ? t('userForm.usernameHelpEdit') : t('userForm.usernameHelpCreate') }}
        </span>
      </template>
    </NFormItem>
    <NFormItem
      :label="t('userForm.emailLabel')"
      required
      :label-props="{ for: 'user-email' }"
      :validation-status="emailError ? 'error' : undefined"
    >
      <div class="control-ripple input-ripple-field" :class="{ 'is-error': Boolean(emailError) }">
        <NInput
          v-model:value="model.email"
          :disabled="pending"
          placeholder="name@example.com"
          :input-props="{
            id: 'user-email',
            'aria-label': t('userForm.emailLabel'),
            required: true,
            'aria-invalid': Boolean(emailError),
            'aria-describedby': emailError ? 'user-email-error' : 'user-email-help',
            autocomplete: 'off',
            autocapitalize: 'none',
            spellcheck: false,
          }"
          @blur="validate('email')"
          @update:value="errors.email = ''"
        />
      </div>
      <template #feedback>
        <span v-if="emailError" id="user-email-error">{{ emailError }}</span>
        <span v-else id="user-email-help">{{ t('userForm.emailHelp') }}</span>
      </template>
    </NFormItem>
    <NFormItem
      :label="t('userForm.displayNameLabel')"
      :label-props="{ for: 'user-display-name' }"
      :validation-status="displayNameError ? 'error' : undefined"
    >
      <div
        class="control-ripple input-ripple-field"
        :class="{ 'is-error': Boolean(displayNameError) }"
      >
        <NInput
          v-model:value="model.display_name"
          :disabled="pending"
          :placeholder="t('userForm.displayNamePlaceholder')"
          :input-props="{
            id: 'user-display-name',
            'aria-label': t('userForm.displayNameLabel'),
            'aria-invalid': Boolean(displayNameError),
            'aria-describedby': displayNameError
              ? 'user-display-name-error'
              : 'user-display-name-help',
            autocomplete: 'off',
          }"
          @blur="validate('display_name')"
          @update:value="errors.display_name = ''"
        />
      </div>
      <template #feedback>
        <span v-if="displayNameError" id="user-display-name-error">
          {{ displayNameError }}
        </span>
        <span v-else id="user-display-name-help">{{ t('userForm.displayNameHelp') }}</span>
      </template>
    </NFormItem>
    <p v-if="!user" class="muted form-note">{{ t('userForm.note') }}</p>
    <div class="button-row form-actions">
      <NButton attr-type="button" :disabled="pending" @click="emit('cancel')">
        {{ t('common.cancel') }}
      </NButton>
      <NButton type="primary" attr-type="submit" :loading="pending" :disabled="pending">
        {{ user ? t('userForm.save') : t('userForm.create') }}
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
