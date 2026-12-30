# Proposal

## Why

工作台顶部栏目前只有面包屑与静态说明，缺少统一的全局搜索和右侧入口布局。本次补齐 Header 的页面结构与响应式呈现，为后续搜索、设置、语言切换和账户能力预留位置。

## What Changes

- 工作台 Header 左侧展示面包屑，标出“工作空间”和当前页面。
- Header 中间加入预留搜索输入框，带占位提示与可访问名称，不触发搜索或其他行为。
- Header 右侧从左到右依次加入设置、语言切换与头像入口，仅呈现页面效果，不绑定点击行为。
- 桌面端保持三栏对齐；平板压缩次要文字与间距；移动端搜索框换行占满宽度，避免横向溢出。
- 同步 UI 设计基线与验收记录。

## Capabilities

### New Capabilities

无。

### Modified Capabilities

- `application-navigation`：新增工作台 Header 的结构、占位语义与响应式布局要求。

## Impact

- `src/layouts/AppLayout.vue`、`src/components/AppIcon.vue`：Header 布局、响应式样式与搜索／语言图标。
- `design-system/jade-scaffold/MASTER.md`、`docs/verification.md`：同步 UI 基线摘要与实测记录。
- `tests/e2e/navigation.spec.ts`、`tests/e2e/examples.spec.ts`、`tests/e2e/motion.spec.ts`：覆盖 Header 展示、占位状态和相关回归。
- 仅修改 `website`，不新增依赖，不实现搜索、设置、语言切换或账户功能。
