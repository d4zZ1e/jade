# Design

## Context

动机与范围见 `proposal.md`。`LoginForm.vue` 以 `NInput` 循环渲染租户、用户名和密码字段，当前密码输入框在 `#prefix` 使用 `AppIcon` 展示锁图标，图标映射集中在 `AppIcon.vue`。页面遵循 `design-system/jade-scaffold/MASTER.md` 的语义色、控件波纹与可访问性规则，以及 `design-system/jade-scaffold/pages/login.md` 的固定蓝白、48px 输入框、行内校验和静态卡片约束。设计文档 `pages/login.md` 已要求密码默认遮挡且可粘贴、原样处理；本次仅将该字段的可视控制纳入页面交互。

## Goals / Non-Goals

**Goals:**

- 以最小局部状态实现密码遮挡／明文切换，不改变既有校验、提交、主题或持久化边界。
- 通过原生按钮提供鼠标与键盘操作、动态中文可访问名称和忙碌禁用。
- 保持右侧按钮垂直居中、无额外背景和外框线，并复用全局控件波纹。

**Non-Goals:**

- 不新增密码强度、规则校验、记住密码、凭据持久化或认证服务。
- 不改变原密码值、密码自动填充语义、登录提交结构或其他字段。
- 不新增状态管理 Store、图标依赖或自定义视觉体系。

## Decisions

### 局部显隐状态与输入类型

在 `LoginForm.vue` 持有 `showPassword = ref(false)`，命名切换函数使用 `const togglePasswordVisibility = () => {}`。密码字段的 `NInput` 根据 `showPassword` 在 `password` 与 `text` 之间切换，其余字段仍为 `text`。显隐状态仅存在于组件生命周期内，不写入 Pinia、localStorage、日志或提交载荷；离开登录页后随组件销毁恢复默认遮挡。切换只更新输入类型，不修改 `v-model` 值，因此已输入的原始密码（含首尾空格）和 `autocomplete="current-password"` 保持不变。

### 后缀图标按钮与可访问性

仅在密码字段的 `NInput` `#suffix` 插槽渲染原生 `<button type="button">`，避免在现有字段循环中给其他字段增加空插槽节点。按钮禁用时绑定 `busy`，与输入框和登录按钮同步；`type="button"` 确保激活不会隐式提交表单。按钮使用 `aria-label` 在“显示密码”与“隐藏密码”间切换，设置 `aria-pressed` 表示当前是否明文、`aria-controls` 指向密码输入框，图标由装饰性 `AppIcon` 提供并自动 `aria-hidden`。鼠标按下时使用 `@mousedown.prevent` 保持输入焦点不跳到按钮，键盘仍可 Tab 到按钮并用 Enter／Space 切换。

### 图标与样式

在 `AppIcon.vue` 引入 `@vicons/tabler` 已有的 `Eye` 与 `EyeOff` 并注册 `eye`／`eyeOff` 名称；默认隐藏时显示 `eye`，显示密码后切换为 `eyeOff`。按钮加入 `control-ripple` 类复用全局波纹，尺寸 32×32 CSS px、透明背景、无边框、8px 圆角，颜色继承输入框后缀的 `--color-text-muted`，悬停时改用 `--color-text`，禁用时保留鼠标禁用光标并降低透明度。后缀间隙使用 8px，确保 375px 小屏不产生横向溢出。

### 验证策略

组件单测验证默认遮挡、`type="text"` 切换、按钮可访问名称与按压状态、密码值不变、再次遮挡以及点击按钮不触发表单提交或模拟服务；既有 `expectDisabled` 同时验证忙碌期间新增按钮与全部控件禁用。Playwright 在桌面与 375px 项目验证键盘 Enter 切换、鼠标点击恢复遮挡、值与自动填充属性保持、状态播报不触发及无跳转，并回归登录页全部布局、主题、焦点与校验用例。

## Risks / Trade-offs

- [切换输入类型可能丢弃值或破坏自动填充] → 保持同一受控 `NInput` 与原有 `autocomplete`，以单测和真实浏览器断言值不变、提交载荷原样。
- [图标按钮抢占输入焦点或误提交] → 使用 `type="button"`、鼠标 `mousedown` 阻止焦点转移，并验证点击与键盘路径均不提交表单。
- [忙碌期间仍可切换导致状态不一致] → 按钮显式绑定 `busy` 禁用，并与全表单禁用测试共同验证。
- [新增后缀让 375px 输入区域拥挤压] → 图标固定 32px、后缀间距 8px，并运行移动端溢出与输入中线回归。

## Migration Plan

无数据迁移或新增依赖。回退时移除 `showPassword` 状态、后缀按钮、按钮样式及 `eye`／`eyeOff` 映射，即可恢复固定遮挡的密码输入框，现有表单提交与存储结构不受影响。
