# Proposal

## Why

当前 website 目录只有 OpenSpec 配置和占位文件，尚无可启动的前端工程。需要为后续功能开发建立 Vue + TypeScript + Pinia + Naive UI 的统一起点，让开发者能够直接运行、验证并扩展应用。

## What Changes

- 建立基于 Vite 的 Vue 3 SPA，采用 TypeScript 严格模式、Composition API 和 `<script setup lang="ts">`。
- 提供统一的依赖安装、开发、类型检查、代码检查、格式检查、测试、构建与预览命令，并编写中文上手文档。
- 接入 Vue Router，提供首页、组件示例、偏好设置和 404 页面，支持路由懒加载、活动导航与响应式应用布局。
- 接入 Pinia，提供主题偏好持久化及跨页面共享状态示例，明确共享状态与页面局部状态的边界。
- 接入 Naive UI 全局配置与反馈 Provider，提供中文组件文案、浅色／深色／跟随系统主题。
- 基于 ui-ux-pro-max 的适用建议建立简洁、可访问的界面基线，提供表单校验、加载、成功、失败与空状态示例。
- 提供关键行为的自动化测试和手工验收步骤，不引入实际后端服务。

## Capabilities

### New Capabilities

- `development-workflow`: 可复现的开发环境、工程命令、类型与质量检查、环境配置及开发文档。
- `application-navigation`: 可直达的页面、统一布局、活动导航、404 恢复与键盘导航。
- `appearance-preferences`: 浅色／深色／系统主题、偏好保存、系统变化响应和全局视觉配置。
- `component-examples`: 可运行的 Pinia 共享状态、Naive UI 表单与本地模拟数据状态示例。

### Modified Capabilities

无。当前没有已有主规格。

## Impact

- 后续实现将新增根工程配置、`src/`、`public/`、测试文件与 README，保留现有 OpenSpec 文件。
- 运行时依赖包括 Vue、Vue Router、Pinia、Naive UI；开发依赖包括 Vite、TypeScript、vue-tsc、ESLint、Prettier、Vitest、Vue Test Utils 及 Playwright。
- 默认采用 pnpm 单包应用，中文界面，部署为静态 SPA；具体兼容版本在实现时核对并固定在 `packageManager`、Node 版本声明和锁文件中。
- 本轮交付规划文档。默认范围为通用 Web 开发起点；不包含后台管理业务、真实登录鉴权、RBAC、服务端 API、SSR、微前端、多语言框架或发布型脚手架 CLI。
