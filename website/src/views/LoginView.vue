<script setup lang="ts">
import LoginForm from '@/components/login/LoginForm.vue'
import LoginShell from '@/components/login/LoginShell.vue'
import { useRoute, useRouter } from 'vue-router'
import { resolveLoginRedirect, resolveWorkspaceDestination } from '@/router/auth'
import { WORKSPACE_SELECTION_PATH } from '@/router/navigation'
import { useAuthStore } from '@/stores/auth'
import { t } from '@/i18n'

const router = useRouter()
const route = useRoute()
const auth = useAuthStore()
const enterWorkspace = () => {
  const current = auth.currentWorkspace
  if (current) {
    void router.replace(resolveWorkspaceDestination(route.query.redirect, current, router))
    return
  }
  void router.replace({
    path: WORKSPACE_SELECTION_PATH,
    query: { redirect: resolveLoginRedirect(route.query.redirect, router) },
  })
}
</script>

<template>
  <LoginShell
    :eyebrow="t('login.eyebrow')"
    :title="t('login.title')"
    title-id="login-title"
    :description="t('login.description')"
    :caption="t('login.caption')"
  >
    <LoginForm @authenticated="enterWorkspace" />
  </LoginShell>
</template>
