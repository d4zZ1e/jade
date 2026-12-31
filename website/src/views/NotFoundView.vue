<script setup lang="ts">
import { RouterLink } from 'vue-router'
</script>

<template>
  <section class="panel not-found">
    <span class="eyebrow">404 / PAGE NOT FOUND</span>
    <h1>这一页暂时没有找到</h1>
    <p class="muted">地址可能有误或页面已移除，请返回租户管理。</p>
    <RouterLink to="/tenants" class="primary-link control-ripple">返回租户管理</RouterLink>
  </section>
</template>

<style scoped>
.not-found {
  padding: 48px 32px;
}
.not-found p {
  margin: 16px 0 24px;
}
.primary-link {
  display: inline-flex;
  align-items: center;
  min-height: 44px;
  padding: 8px 20px;
  border-radius: var(--radius-control, 8px);
  background: var(--color-primary);
  color: var(--color-on-primary);
  text-decoration: none;
}
</style>
