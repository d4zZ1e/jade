# Tasks

以下复选框跟踪本变更的实施和验收进度。

## 1. 设置抽屉入口与交互

- [x] 1.1 依据 `design-system/jade-scaffold/MASTER.md` 的页面布局、响应式、焦点与无障碍规则，在 `SettingsDrawer.vue` 和 `AppLayout.vue` 实现右侧抽屉、关闭按钮、Escape 关闭与焦点返回；隐藏顶栏时保留右下角设置入口。验证：`tests/e2e/settings-drawer.spec.ts` 覆盖打开、关闭、焦点恢复、隐藏顶栏入口与无横向溢出。
- [x] 1.2 在抽屉顶部实现“主题设置”“框架布局”Tabs 与键盘方向键、Home／End、Enter／Space 切换，并补齐可访问 `tab`／`tabpanel` 语义。验证：`tests/e2e/settings-drawer.spec.ts` 的键盘切换与 ARIA 断言通过。
- [x] 1.3 调整主题模式图标居中、底栏版权信息居中，并移除抽屉关闭按钮背景与外框线。验证：E2E 几何与计算样式断言在桌面及移动项目通过。

## 2. 主题设置与视觉 token

- [x] 2.1 接入 `light`／`dark`／`system` 图标式主题模式，继续复用 `jade-scaffold:appearance:v1`。验证：现有主题 E2E、Provider 单测与新增抽屉用例通过。
- [x] 2.2 在 `themeColorPresets` 与 `src/theme/tokens.ts` 增加 6 组 Naive UI 风格预设配色，并同步 CSS 语义变量与 Naive UI overrides；保持背景、面板、正文与错误语义色一致。验证：E2E 检查森屿绿主色同步，`appearance.spec.ts` 与主题单测回归通过。
- [x] 2.3 实现 0–20px 圆角 Slider 与 `--radius-control`／`--radius-card` 联动，并保持登录页固定蓝白与 8px 圆角。验证：E2E 检查圆角即时生效与刷新恢复，登录页回归通过。

## 3. 框架布局与动效

- [x] 3.1 实现顶栏高度／显示、面包屑／图标、侧栏宽度／折叠宽度／折叠后菜单名、底栏显示／固定／高度／版权文案设置。验证：E2E 检查桌面、平板与移动布局、固定底栏、折叠菜单名与持久化。
- [x] 3.2 让动画类型同时作用于工作台页面与设置抽屉 Tabs，使用 `src/theme/motion.ts` token 实现滑动淡入、淡入淡出、缩放淡入与无动画，减少动态效果时直接切换。验证：`tests/e2e/settings-drawer.spec.ts` 实际采样透明度、位移与缩放，`motion.spec.ts` 回归通过。

## 4. 持久化、文档与集成验收

- [x] 4.1 新增 `useWorkspaceSettingsStore` 保存 `jade-scaffold:workspace-settings:v1`，对损坏、未知和越界字段安全回退或钳制，存储失败时保留会话状态。验证：`tests/unit/settings.test.ts` 与持久化 E2E 通过。
- [x] 4.2 同步 README、`design-system/jade-scaffold/MASTER.md` 与 `docs/verification.md` 的设置抽屉、布局、主题与动效说明。验证：`pnpm format:check`、`pnpm lint` 通过。
- [x] 4.3 完成全量回归。验证：`pnpm typecheck`、`pnpm lint`、`pnpm test:unit`（10 个文件、69 项）与 `pnpm build` 通过；本机 Chrome 下完整 Playwright 套件 88 项中 84 项通过、4 项按设计跳过，设置抽屉专项 9 项通过、1 项移动端跳过。

## Workflow follow-up

- 实施完成后按独立指令同步主规格并归档；归档不属于上述实施任务进度。
