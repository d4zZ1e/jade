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
const errors = reactive({ username: '', email: '', display_name: '' })
const summary = ref<HTMLElement>()
const submitted = ref(false)
const submittedUsername = ref('')
const submittedEmail = ref('')
const usernameConflictMessage = computed(() =>
  props.usernameConflict && submittedUsername.value === normalizeUsername(model.username)
    ? '该用户名已存在，请使用其他用户名。'
    : '',
)
const emailConflictMessage = computed(() =>
  props.emailConflict && submittedEmail.value === normalizeEmail(model.email)
    ? '该邮箱已被其他用户使用，请更换邮箱。'
    : '',
)
const usernameError = computed(() => errors.username || usernameConflictMessage.value)
const emailError = computed(() => errors.email || emailConflictMessage.value)
const invalidFields = computed(() =>
  (['username', 'email', 'display_name'] as const).filter((field) =>
    field === 'username'
      ? usernameError.value
      : field === 'email'
        ? emailError.value
        : errors.display_name,
  ),
)
const fieldError = (field: 'username' | 'email' | 'display_name') =>
  field === 'username'
    ? usernameError.value
    : field === 'email'
      ? emailError.value
      : errors.display_name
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
  errors[field] =
    field === 'username'
      ? props.user
        ? ''
        : validateUsername(model.username)
      : field === 'email'
        ? validateEmail(model.email)
        : validateDisplayName(model.display_name)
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
        <a :href="`#user-${field}`" @click.prevent="focusField(field)">{{ fieldError(field) }}</a>
      </li>
    </ul>
  </div>
  <NForm novalidate :disabled="pending" :aria-busy="pending" @submit.prevent="handleSubmit">
    <NFormItem
      label="用户名"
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
          placeholder="例如：alice.admin"
          :input-props="{
            id: 'user-username',
            'aria-label': '用户名',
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
          {{
            user
              ? '用户名创建后不可修改。'
              : '3–32 位字母、数字、点、下划线或连字符，大写字母自动转为小写。'
          }}
        </span>
      </template>
    </NFormItem>
    <NFormItem
      label="邮箱"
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
            'aria-label': '邮箱',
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
        <span v-else id="user-email-help">5–254 个字符的有效邮箱地址，大写字母自动转为小写。</span>
      </template>
    </NFormItem>
    <NFormItem
      label="显示名称"
      :label-props="{ for: 'user-display-name' }"
      :validation-status="errors.display_name ? 'error' : undefined"
    >
      <div
        class="control-ripple input-ripple-field"
        :class="{ 'is-error': Boolean(errors.display_name) }"
      >
        <NInput
          v-model:value="model.display_name"
          :disabled="pending"
          placeholder="可选，例如：Alice"
          :input-props="{
            id: 'user-display-name',
            'aria-label': '显示名称',
            'aria-invalid': Boolean(errors.display_name),
            'aria-describedby': errors.display_name
              ? 'user-display-name-error'
              : 'user-display-name-help',
            autocomplete: 'off',
          }"
          @blur="validate('display_name')"
          @update:value="errors.display_name = ''"
        />
      </div>
      <template #feedback>
        <span v-if="errors.display_name" id="user-display-name-error">
          {{ errors.display_name }}
        </span>
        <span v-else id="user-display-name-help">
          可选，最多 100 个字符；留空则不设置显示名称。
        </span>
      </template>
    </NFormItem>
    <p v-if="!user" class="muted form-note">新用户创建后默认启用。</p>
    <div class="button-row form-actions">
      <NButton attr-type="button" :disabled="pending" @click="emit('cancel')">取消</NButton>
      <NButton type="primary" attr-type="submit" :loading="pending" :disabled="pending">
        {{ user ? '保存修改' : '创建用户' }}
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
