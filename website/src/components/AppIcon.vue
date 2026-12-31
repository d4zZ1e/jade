<script setup lang="ts">
import type { Component } from 'vue'
import {
  ArrowsHorizontal,
  ArrowRight,
  BorderRadius,
  Building,
  Check,
  Code,
  Components,
  DeviceDesktop,
  Diamond,
  Eye,
  EyeOff,
  Home,
  Language,
  LayoutBottombar,
  LayoutList,
  LayoutNavbar,
  LayoutSidebar,
  LayoutSidebarLeftCollapse,
  LayoutSidebarLeftExpand,
  Lock,
  Login,
  Menu2,
  Moon,
  Palette,
  Search,
  Settings,
  Sun,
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
  eye: Eye,
  eyeOff: EyeOff,
  sun: Sun,
  moon: Moon,
  system: DeviceDesktop,
  palette: Palette,
  radius: BorderRadius,
  topbar: LayoutNavbar,
  breadcrumb: LayoutList,
  sidebar: LayoutSidebar,
  footer: LayoutBottombar,
  animation: ArrowsHorizontal,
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
