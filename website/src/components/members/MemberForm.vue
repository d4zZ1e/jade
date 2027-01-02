<script setup lang="ts">
import { computed, nextTick, reactive, ref, watch } from 'vue'
import { NAlert, NButton, NForm, NFormItem, NInput } from 'naive-ui'
import { normalizeMemberUserId, validateMemberUserId } from '@/types/member'
import type { MemberInput } from '@/types/member'
import { t } from '@/i18n'
import type { MessageKey } from '@/i18n'

const props = defineProps<{
  pending: boolean
  error: string
  duplicateMember: boolean
  userNotFound: boolean
}>()
const emit = defineEmits<{ submit: [input: MemberInput]; cancel: [] }>()
const model = reactive<MemberInput>({ user_id: '' })
const errors = reactive<{ user_id: MessageKey | '' }>({ user_id: '' })
const submittedUserId = ref('')
const duplicateMessage = computed(() =>
  props.duplicateMember && submittedUserId.value === normalizeMemberUserId(model.user_id)
    ? t('memberForm.duplicate')
    : '',
)
const userNotFoundMessage = computed(() =>
  props.userNotFound && submittedUserId.value === normalizeMemberUserId(model.user_id)
    ? t('memberForm.userNotFound')
    : '',
)
const userIdError = computed(
  () =>
    (errors.user_id ? t(errors.user_id) : '') ||
    duplicateMessage.value ||
    userNotFoundMessage.value,
)
const focusField = () => document.getElementById('member-user-id')?.focus()
watch(
  () => props.duplicateMember,
  async (value) => {
    if (value) {
      await nextTick()
      focusField()
    }
  },
)
watch(
  () => props.userNotFound,
  async (value) => {
    if (value) {
      await nextTick()
      focusField()
    }
  },
)
const validate = () => {
  errors.user_id = validateMemberUserId(model.user_id) ? 'validation.memberUserId' : ''
}
const handleSubmit = async () => {
  if (props.pending) return
  validate()
  if (errors.user_id) {
    await nextTick()
    focusField()
    return
  }
  submittedUserId.value = normalizeMemberUserId(model.user_id)
  emit('submit', { ...model })
}
</script>

<template>
  <NAlert
    v-if="error && !duplicateMember && !userNotFound"
    type="error"
    :title="t('memberForm.errorTitle')"
    class="form-error"
    role="alert"
  >
    {{ error }}
  </NAlert>
  <NForm novalidate :disabled="pending" :aria-busy="pending" @submit.prevent="handleSubmit">
    <NFormItem
      :label="t('memberForm.userIdLabel')"
      required
      :label-props="{ for: 'member-user-id' }"
      :validation-status="userIdError ? 'error' : undefined"
    >
      <div class="control-ripple input-ripple-field" :class="{ 'is-error': Boolean(userIdError) }">
        <NInput
          v-model:value="model.user_id"
          :disabled="pending"
          :placeholder="t('memberForm.userIdPlaceholder')"
          :input-props="{
            id: 'member-user-id',
            'aria-label': t('memberForm.userIdLabel'),
            required: true,
            'aria-invalid': Boolean(userIdError),
            'aria-describedby': userIdError ? 'member-user-id-error' : 'member-user-id-help',
            autocomplete: 'off',
            inputmode: 'numeric',
            spellcheck: false,
          }"
          @blur="validate"
          @update:value="errors.user_id = ''"
        />
      </div>
      <template #feedback>
        <span v-if="userIdError" id="member-user-id-error">{{ userIdError }}</span>
        <span v-else id="member-user-id-help">{{ t('memberForm.userIdHelp') }}</span>
      </template>
    </NFormItem>
    <p class="muted form-note">{{ t('memberForm.note') }}</p>
    <div class="button-row form-actions">
      <NButton attr-type="button" :disabled="pending" @click="emit('cancel')">
        {{ t('common.cancel') }}
      </NButton>
      <NButton type="primary" attr-type="submit" :loading="pending" :disabled="pending">
        {{ t('memberForm.submit') }}
      </NButton>
    </div>
  </NForm>
</template>

<style scoped>
.form-error {
  margin-bottom: 12px;
  overflow-wrap: anywhere;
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
