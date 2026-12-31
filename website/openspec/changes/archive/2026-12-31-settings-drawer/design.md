# Design

## Context

本次实现遵循 `design-system/jade-scaffold/MASTER.md` 的蓝白／深蓝语义色、圆角、响应式布局、页面动效、控件波纹与可访问性规则。现有主题模式由 `useAppearanceStore` 保存，工作台已有固定顶栏、侧栏和底栏；设置抽屉需要在不改变路由与登录页独立外观的前提下，将外观与框架偏好统一接入工作台外壳。

## Goals / Non-Goals

**Goals:**

- 提供可键盘操作、可即时预览且可持久化的设置抽屉。
- 主题配色与圆角统一驱动 CSS 语义变量和 Naive UI 主题覆盖。
- 框架布局参数驱动现有外壳，并在隐藏顶栏后保留恢复入口。
- 动画类型同时驱动页面与设置抽屉 Tabs，减少动态效果时直接呈现最终状态。

**Non-Goals:**

- 不改变登录页固定蓝白浅色与 8px 圆角外观。
- 不新增后端服务、认证、语言切换或搜索功能。
- 不改变既有导航结构和页面业务内容。

## Decisions

### 状态与持久化

新增 `useWorkspaceSettingsStore`，保存配色、圆角、顶栏、面包屑、侧栏、底栏与动画偏好到 `jade-scaffold:workspace-settings:v1`；原主题模式继续由 `useAppearanceStore` 保存到 `jade-scaffold:appearance:v1`。解析本地数据时逐字段校验枚举与范围，非法或越界值回退默认值或钳制到支持范围；存储访问失败时保留当前会话状态。

### 主题与圆角

`src/theme/tokens.ts` 提供预设配色及 `getSemanticPalette`、`getThemeOverrides` 与 `applyDocumentTheme`。预设只替换主色家族及相关焦点色，背景、面板、正文、分隔线与错误色保持统一语义；圆角同步写入 `--radius-control`／`--radius-card` 与 Naive UI common overrides。登录场景固定使用默认蓝白 palette 与 8px 圆角。

### 抽屉与无障碍

`SettingsDrawer` 使用 Naive UI `NDrawer` 从右侧打开，顶部两个 Tabs 暴露 `tab`／`tabpanel` 语义并支持方向键、Home／End、Enter／Space。关闭按钮移除背景与外框线；Escape 或关闭后焦点返回原设置入口。隐藏顶栏时在右下角保留设置悬浮入口，固定底栏时调整入口位置。

### 框架布局

`AppLayout` 以 CSS 变量驱动顶栏、侧栏、折叠宽度和底栏高度，侧栏折叠后可选显示纵向图标与菜单名；底栏可随正文滚动或移出滚动区固定，版权信息居中。面包屑、顶栏和底栏显隐由设置状态控制，隐藏顶栏后仍保留恢复入口。

### 抽屉标签动效

设置抽屉 Tabs 使用 Naive UI `animated` 过渡结构，并以当前动画类型选择滑动淡入、淡入淡出、缩放淡入或无动画。时长、缓动、位移和缩放取自 `src/theme/motion.ts`，不另外硬编码参数；`prefers-reduced-motion` 生效时关闭 Tabs 过渡。

## Risks / Trade-offs

- [隐藏顶栏后失去恢复入口] → 保留右下角设置悬浮入口，并在固定底栏时上移避开底栏。
- [异常本地数据破坏布局] → 对颜色、动画枚举与所有尺寸执行字段级校验和范围钳制。
- [抽屉内容在切换时横向溢出] → 使用受控 Tabs 过渡并限制最小宽度，已在桌面与移动端验证无横向滚动。
- [页面与 Tabs 动画规则分散] → 共用 `motionDuration`、`motionEasing`、`motionDistance` 与 `motionScale` token，并在减少动态效果时统一退化。

## Migration Plan

无数据迁移或新增依赖。保留原 `jade-scaffold:appearance:v1` 主题键；工作台设置新增本地键。移除设置抽屉或恢复默认值即可回退，不影响现有路由、登录与示例数据。本次实施完成后按独立指令同步主规格并归档。
