<script setup lang="ts">
import { RouterLink } from 'vue-router'
import { navigation } from '@/router/navigation'
import AppIcon from '@/components/AppIcon.vue'

const emit = defineEmits<{ navigate: [] }>()
</script>

<template>
  <nav aria-label="主导航" class="app-navigation">
    <RouterLink
      v-for="item in navigation"
      :key="item.path"
      :to="item.path"
      class="nav-link"
      @click="emit('navigate')"
    >
      <AppIcon :name="item.icon" />
      <span>{{ item.title }}</span>
    </RouterLink>
  </nav>
</template>

<style scoped>
.app-navigation {
  display: grid;
  gap: 8px;
}
.nav-link {
  display: flex;
  gap: 12px;
  align-items: center;
  min-height: 44px;
  padding: 12px 16px;
  color: var(--color-text-muted);
  text-decoration: none;
  border-radius: 8px;
  border: 1px solid transparent;
  transition:
    background-color 150ms,
    color 150ms;
}
.nav-link:hover {
  color: var(--color-text);
  background: var(--color-background);
}
.nav-link.router-link-exact-active {
  color: var(--color-primary);
  background: color-mix(in srgb, var(--color-primary) 7%, var(--color-surface));
  border-color: color-mix(in srgb, var(--color-primary) 30%, var(--color-surface));
  font-weight: 600;
}
</style>
