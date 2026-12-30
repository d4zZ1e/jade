# Design

## Context

本次实现遵循 `design-system/jade-scaffold/MASTER.md` 的页面布局、蓝白语义色、控件边框波纹、动效与可访问性规则。现有 `AppLayout` 顶部栏包含移动导航按钮、面包屑与静态技术栈文字；本次用三栏 Header 替换原静态说明，并为移动端保留导航抽屉入口。

只实现页面效果：搜索框使用 Naive UI `NInput` 与搜索图标，不绑定查询、回车或状态；设置、语言切换与头像使用按钮样式但无点击处理器，不引入路由、下拉菜单或账户逻辑。图标新增线性搜索与语言 SVG，头像使用 `NAvatar` 显示字母 `J`。

## Goals / Non-Goals

**Goals:**

- 桌面端左侧面包屑、中间搜索框、右侧入口三组信息清晰对齐。
- 搜索框复用全局 `.control-ripple.input-ripple-field` 波纹与焦点基线。
- 在 375、768、1024、1440 CSS px 下保持可读、无横向溢出。

**Non-Goals:**

- 不实现全局搜索、设置跳转、语言切换、账户菜单或登录状态。
- 不改动侧栏折叠、正文 `NScrollbar`、路由转场与示例页业务行为。

## Decisions

### Header 结构

使用 CSS Grid 三栏：`minmax(0, 1fr) auto minmax(0, 1fr)`。左侧 `topbar-left` 容纳移动导航按钮与 `nav.breadcrumb`，面包屑使用 `aria-current="page"` 标识当前页；中间搜索框通过固定宽度区间 `clamp(220px, 30vw, 360px)` 居中；右侧 `topbar-actions` 从左到右放置 `button[aria-label="设置"]`、`button[aria-label="切换语言"]` 与 `button[aria-label="账户：Jade"]`。

搜索框包装层复用 `.control-ripple.input-ripple-field`，获得与基线一致的 2px 聚焦边框和双层波纹；输入框设置 `aria-label="全局搜索（暂未开放）"` 与占位文案“搜索页面、组件或文档”，不绑定 `v-model`、`@keydown` 或 `@submit`。

### 响应式

- `≥1024px`：三栏布局，右侧设置图标、语言图标 + “中文”文字、圆形头像。
- `768–1023px`：三栏紧凑布局，隐藏面包屑根节点、分隔线和语言文字，搜索框缩窄至 `clamp(180px, 28vw, 260px)`，三个入口保持 44×44 CSS px。
- `<768px`：Header 改为两行，第一行为移动导航按钮、当前页面名称与三个右侧入口，第二行为通栏搜索框；保留既有抽屉触发与焦点恢复逻辑。

### 视觉与可访问性

按钮均为 `type="button"` 并带中文可访问名称；图标对辅助技术隐藏；焦点使用全局 `focus-visible` 外圈；搜索框与按钮沿用蓝白语义 token、8px 圆角及 150ms 颜色／背景反馈。Header 固定在工作台顶部，正文继续在 `NScrollbar` 内独立滚动。

## Risks / Trade-offs

- [占位按钮被误认为可用功能] → 仅保留视觉与可访问名称，规格明确其当前不触发业务；后续功能需独立变更。
- [新增 Header 波纹包装影响旧测试选择器] → 将表单测试改为精确匹配名称字段包装层，避免误选 Header 搜索框。
- [移动端 Header 增高影响滚动] → 使用两行自适应高度并复跑完整 E2E，确认正文滚动、减少动态效果和四档视口无溢出。

## Migration Plan

无需数据迁移或新增依赖。去掉占位搜索／右侧入口及样式即可回退；用户已保存的侧栏、主题与计数状态不受影响。本次实施完成后按独立指令同步规格并归档。
