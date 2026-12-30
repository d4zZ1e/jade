import type { Component } from 'vue'
import { M as MotionVue } from 'motion-v'

// motion-v 的 m 组件是泛型函数组件，动态 as 时 vue-tsc 无法稳定推断标签属性，这里按通用组件暴露。
export const Motion = MotionVue as unknown as Component
