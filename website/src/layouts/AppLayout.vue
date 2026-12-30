<script setup lang="ts">
import { ref } from 'vue'
import { useRoute } from 'vue-router'
import { NDrawer, NDrawerContent } from 'naive-ui'
import { appTitle } from '@/config/env'
import AppNavigation from '@/components/AppNavigation.vue'
import AppIcon from '@/components/AppIcon.vue'

const route = useRoute()
const menuOpen = ref(false)
const menuTrigger = ref<HTMLButtonElement>()
const restoreTrigger = ref(true)
const openMenu = () => {
  restoreTrigger.value = true
  menuOpen.value = true
}
const closeMenu = () => {
  menuOpen.value = false
}
const closeForNavigation = () => {
  restoreTrigger.value = false
  closeMenu()
}
const afterDrawerLeave = () => {
  if (restoreTrigger.value) menuTrigger.value?.focus()
  else document.getElementById('main-content')?.focus({ preventScroll: true })
}
</script>

<template>
  <div class="app-shell">
    <a class="skip-link" href="#main-content">跳转到主内容</a>
    <aside class="sidebar" aria-label="工作空间侧栏">
      <div class="brand">
        <span class="brand-mark"><AppIcon name="jade" :size="24" /></span>
        <div class="brand-copy">
          <strong>{{ appTitle }}</strong>
          <span>你的下一个开发起点</span>
        </div>
      </div>
      <div class="navigation-heading">工作空间</div>
      <AppNavigation />
      <div class="sidebar-note">
        <span class="sidebar-note-line"></span>
        <p>
          清晰的结构，
          <br />
          自由的扩展。
        </p>
        <span>BUILT FOR YOUR NEXT IDEA</span>
      </div>
      <div class="sidebar-footer">
        <span class="status-dot" aria-hidden="true"></span>
        <span>Jade · v0.1.0</span>
      </div>
    </aside>
    <div class="workspace">
      <header class="topbar">
        <button
          ref="menuTrigger"
          class="icon-button menu-trigger"
          aria-label="打开导航"
          :aria-expanded="menuOpen"
          @click="openMenu"
        >
          <AppIcon name="menu" />
        </button>
        <div class="breadcrumb">
          <span class="breadcrumb-root">工作空间</span>
          <span class="breadcrumb-divider" aria-hidden="true">/</span>
          <span>{{ route.meta.title }}</span>
        </div>
        <span class="topbar-caption">
          Vue
          <span aria-hidden="true">/</span>
          TypeScript
        </span>
      </header>
      <main id="main-content" tabindex="-1" class="main-content"><slot /></main>
      <footer class="workspace-footer">
        <span>{{ appTitle }}</span>
        <span>为构建留出更多空间。</span>
      </footer>
    </div>
    <NDrawer
      v-model:show="menuOpen"
      :width="280"
      placement="left"
      :trap-focus="true"
      :auto-focus="true"
      @after-leave="afterDrawerLeave"
    >
      <NDrawerContent :closable="false" body-content-class="drawer-content">
        <template #header>
          <div class="drawer-header">
            <strong>{{ appTitle }}</strong>
            <button class="icon-button" aria-label="关闭导航" @click="closeMenu">
              <AppIcon name="close" />
            </button>
          </div>
        </template>
        <AppNavigation @navigate="closeForNavigation" />
      </NDrawerContent>
    </NDrawer>
  </div>
</template>

<style scoped>
.app-shell {
  min-height: 100dvh;
}
.sidebar {
  width: 232px;
  position: fixed;
  inset: 0 auto 0 0;
  z-index: 20;
  display: flex;
  flex-direction: column;
  padding: 32px 16px 20px;
  border-right: 1px solid var(--color-divider);
  background: var(--color-surface);
  overflow-y: auto;
}
.brand {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 0 8px;
  margin-bottom: 48px;
}
.brand-mark {
  display: grid;
  place-items: center;
  width: 40px;
  height: 40px;
  flex: 0 0 auto;
  border-radius: 10px;
  background: var(--color-primary);
  color: var(--color-on-primary);
}
.brand-copy {
  min-width: 0;
}
.brand-copy strong {
  display: block;
  font-size: 16px;
  font-weight: 650;
  overflow-wrap: anywhere;
}
.brand-copy > span {
  display: block;
  font-size: 12px;
  color: var(--color-text-muted);
  margin-top: 4px;
}
.navigation-heading {
  padding: 0 16px;
  margin-bottom: 12px;
  color: var(--color-text-muted);
  font-size: 12px;
}
.sidebar-note {
  margin-top: auto;
  padding: 64px 16px 32px;
}
.sidebar-note-line {
  display: block;
  width: 24px;
  height: 2px;
  background: var(--color-primary);
  margin-bottom: 16px;
}
.sidebar-note p {
  font-size: 18px;
  font-weight: 500;
  line-height: 1.7;
}
.sidebar-note > span:last-child {
  display: block;
  font-size: 10px;
  letter-spacing: 0.08em;
  margin-top: 12px;
  color: var(--color-text-muted);
}
.sidebar-footer {
  display: flex;
  gap: 8px;
  align-items: center;
  border-top: 1px solid var(--color-divider);
  padding: 20px 16px 0;
  font-size: 12px;
  color: var(--color-text-muted);
}
.status-dot {
  height: 6px;
  width: 6px;
  border-radius: 50%;
  background: var(--color-primary);
}
.workspace {
  margin-left: 232px;
  min-width: 0;
}
.topbar {
  min-height: 80px;
  display: flex;
  align-items: center;
  gap: 16px;
  padding: 16px 32px;
  background: var(--color-surface);
  border-bottom: 1px solid var(--color-divider);
}
.breadcrumb {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 12px;
  font-size: 14px;
}
.breadcrumb-root,
.breadcrumb-divider,
.topbar-caption {
  color: var(--color-text-muted);
}
.topbar-caption {
  margin-left: auto;
  white-space: nowrap;
  font-size: 12px;
}
.topbar-caption > span {
  padding: 0 8px;
}
.main-content {
  max-width: 1200px;
  padding: 32px;
  margin: 0 auto;
  min-height: calc(100dvh - 152px);
  overflow-wrap: anywhere;
}
.workspace-footer {
  display: flex;
  flex-wrap: wrap;
  justify-content: space-between;
  gap: 8px;
  max-width: 1200px;
  margin: 0 auto;
  padding: 24px 32px;
  font-size: 12px;
  color: var(--color-text-muted);
}
.icon-button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  height: 44px;
  width: 44px;
  padding: 0;
  flex: 0 0 auto;
  border: 1px solid var(--color-control-border);
  border-radius: 8px;
  background: var(--color-surface);
  color: var(--color-text);
  transition: background-color 150ms;
}
.icon-button:hover {
  background: var(--color-background);
}
.menu-trigger {
  display: none;
}
.drawer-header {
  display: flex;
  justify-content: space-between;
  gap: 16px;
  align-items: center;
  width: 100%;
}
.drawer-header strong {
  overflow-wrap: anywhere;
}
.skip-link {
  position: fixed;
  top: 8px;
  left: 8px;
  z-index: 10000;
  padding: 12px 16px;
  background: var(--color-primary);
  color: var(--color-on-primary);
  border-radius: 8px;
  transform: translateY(-180%);
}
.skip-link:focus {
  transform: translateY(0);
}
@media (min-width: 768px) and (max-width: 1023px) {
  .sidebar {
    width: 200px;
    padding-inline: 12px;
  }
  .workspace {
    margin-left: 200px;
  }
  .brand {
    gap: 8px;
    padding: 0;
  }
  .brand-copy strong {
    font-size: 14px;
  }
  .main-content,
  .topbar,
  .workspace-footer {
    padding-inline: 24px;
  }
}
@media (max-width: 767px) {
  .sidebar {
    display: none;
  }
  .workspace {
    margin-left: 0;
  }
  .menu-trigger {
    display: inline-flex;
  }
  .topbar {
    min-height: 76px;
    padding: 16px;
  }
  .main-content {
    padding: 24px 16px;
  }
  .workspace-footer {
    padding: 24px 16px;
  }
  .breadcrumb-root,
  .breadcrumb-divider,
  .topbar-caption {
    display: none;
  }
}
</style>
