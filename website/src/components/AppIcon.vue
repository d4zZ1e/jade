<script setup lang="ts">
import type { Component } from 'vue'
import {
  ArrowRight,
  ArrowsHorizontal,
  BorderRadius,
  Briefcase,
  Building,
  Check,
  ChevronDown,
  Code,
  DeviceDesktop,
  Diamond,
  DoorEnter,
  Eye,
  EyeOff,
  Language,
  LayoutGrid,
  LayoutBottombar,
  LayoutList,
  LayoutNavbar,
  LayoutSidebar,
  LayoutSidebarLeftCollapse,
  LayoutSidebarLeftExpand,
  Lock,
  Menu2,
  Moon,
  Palette,
  Search,
  Settings,
  ShieldCheck,
  Sun,
  User,
  Users,
  X,
} from '@vicons/tabler'

defineProps<{ name: string; size?: number }>()

const icons: Record<string, Component> = {
  settings: Settings,
  search: Search,
  language: Language,
  menu: Menu2,
  close: X,
  sidebarCollapse: LayoutSidebarLeftCollapse,
  sidebarExpand: LayoutSidebarLeftExpand,
  code: Code,
  jade: Diamond,
  tenant: Building,
  user: User,
  member: Users,
  role: ShieldCheck,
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
  arrow: ArrowRight,
  chevronDown: ChevronDown,
  check: Check,
  platform: LayoutGrid,
  workspace: Briefcase,
  logout: DoorEnter,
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
