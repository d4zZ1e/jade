<script setup lang="ts">
import type { Component } from 'vue'
import {
  ArrowRight,
  Building,
  Check,
  Code,
  Components,
  Diamond,
  Home,
  Language,
  LayoutSidebarLeftCollapse,
  LayoutSidebarLeftExpand,
  Lock,
  Login,
  Menu2,
  Search,
  Settings,
  User,
  X,
} from '@vicons/tabler'

defineProps<{ name: string; size?: number }>()

const icons: Record<string, Component> = {
  home: Home,
  examples: Components,
  settings: Settings,
  search: Search,
  language: Language,
  menu: Menu2,
  close: X,
  arrow: ArrowRight,
  sidebarCollapse: LayoutSidebarLeftCollapse,
  sidebarExpand: LayoutSidebarLeftExpand,
  code: Code,
  check: Check,
  jade: Diamond,
  login: Login,
  tenant: Building,
  user: User,
  lock: Lock,
}
</script>

<template>
  <component
    :is="icons[name] ?? icons.code"
    :width="size ?? 20"
    :height="size ?? 20"
    aria-hidden="true"
    focusable="false"
  />
</template>
