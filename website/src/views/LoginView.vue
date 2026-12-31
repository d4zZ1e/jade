<script setup lang="ts">
import LoginForm from '@/components/login/LoginForm.vue'
import LoginShell from '@/components/login/LoginShell.vue'
import { useRoute, useRouter } from 'vue-router'
import { resolveLoginRedirect, resolveWorkspaceDestination } from '@/router/auth'
import { WORKSPACE_SELECTION_PATH } from '@/router/navigation'
import { useAuthStore } from '@/stores/auth'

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
    eyebrow="WELCOME BACK"
    title="欢迎回来"
    title-id="login-title"
    description="登录你的统一账号，继续今天的工作。"
    caption="为下一步，留出空间。"
  >
    <LoginForm @authenticated="enterWorkspace" />
  </LoginShell>
</template>
