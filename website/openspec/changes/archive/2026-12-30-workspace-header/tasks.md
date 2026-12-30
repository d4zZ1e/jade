# Tasks

以下复选框跟踪本变更的实施和验收进度。

## 1. Header 结构与占位入口

- [x] 1.1 依据 MASTER.md 的页面布局、蓝白语义色、控件波纹与可访问性规则，在 `AppLayout.vue` 实现左侧面包屑、中间搜索输入框、右侧设置／语言切换／头像三段式 Header；新增搜索与语言线性图标。验证：`pnpm typecheck`、`pnpm lint` 通过，1440／1024／768／375px Chrome 截图确认顺序与样式。
- [x] 1.2 搜索框复用 `NInput`、全局输入框波纹包装、占位提示与可访问名称；设置、语言切换、头像按钮不绑定点击行为，不触发搜索、跳转或菜单。验证：新增 `navigation.spec.ts` Header 用例断言搜索波纹、入口顺序及点击后 URL 与页面不变。

## 2. 响应式与回归

- [x] 2.1 完成平板隐藏次要文字与移动端两行 Header（搜索框通栏）布局；验证四档视口 `document.documentElement.scrollWidth <= innerWidth`，Chrome 实测桌面、平板、移动端均无横向溢出。
- [x] 2.2 同步 `design-system/jade-scaffold/MASTER.md` 与 `docs/verification.md`，修正既有测试因新增 `.input-ripple-field` 包装产生的选择器歧义并消除减少动态效果用例的固定帧等待竞态；验证：`pnpm typecheck`、`pnpm lint`、`pnpm format:check`、`pnpm test:unit`（59 项）与 `pnpm build` 通过，本机 Chrome 完整 Playwright 套件 78 项中 75 项通过、3 项桌面专属用例在移动项目按设计跳过。

## Workflow follow-up

- 实施完成后等待独立指令同步主规格并归档；归档不属于上述实施任务进度。
