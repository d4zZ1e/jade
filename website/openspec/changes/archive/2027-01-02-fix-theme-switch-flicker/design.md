# Design

## Context

`AppProviders` 的 `watchEffect` 在主题实际结果、配色或圆角变化时调用 `applyDocumentTheme`，更新根元素 `data-theme` 与语义 CSS 变量；Naive UI 组件通过 `NConfigProvider` 重新渲染并更新行内主题变量。`src/styles/global.css` 已禁止 `body` 跨主题过渡，但 Naive UI 的按钮、输入框、滑块、标签页与 `NDrawer` 自带 `0.3s` 的颜色、边框与阴影过渡，因此根画布已切换时抽屉与组件仍从旧主题颜色插值。设计依据为 `design-system/jade-scaffold/MASTER.md` 的「语义色彩」「页面动效」与「交互与可访问性」。

## Goals / Non-Goals

**Goals:** 主题实际结果切换时整页原子更新，消除设置抽屉闪白、中间色与旧底色文本混用；快速连续切换保持稳定；普通交互过渡与减少动态效果不受影响。

**Non-Goals:** 不修改主题模式、配对色板、圆角或布局偏好的存储与校验规则；不改变系统主题监听；不永久关闭 Naive UI 组件的交互过渡；不新增依赖或后端改动。

## Decisions

- **根元素过渡抑制状态**：`applyDocumentTheme` 在比较到已有 `data-theme` 与目标主题不同时，写入新变量前为 `html` 添加 `theme-switching`。`global.css` 仅在 `html.theme-switching` 下对根元素及所有后代与伪元素设置 `transition: none !important`，覆盖 `NDrawer` 传送至 `body` 的节点。
- **跨帧清理时机**：主题写入发生在 Vue 渲染前的 watcher 中，Naive UI 子组件的行内主题变量随后才在同一更新周期内提交。若同步移除类名，组件补丁会重新触发过渡。清理通过连续两个 `requestAnimationFrame` 完成，确保新主题样式至少提交并绘制一帧后再恢复过渡。
- **快速切换竞态与清理**：每次主题变化先取消未完成的帧回调或降级计时器，再重新添加状态并安排两帧清理；持续快速切换期间类名始终保留，最终一次切换后统一恢复。环境不提供 `requestAnimationFrame` 时使用约 32ms 计时器降级；清理仅移除类名，不触碰主题变量或偏好存储。
- **初始化与异常路径**：首次应用主题时不存在旧主题，不添加抑制状态；主题存储读取、系统主题变化与显式选择继续共用 `applyDocumentTheme`，因此都会走同一原子切换路径。存储不可用时仍只影响当前会话；函数均为 `const` 箭头函数。
- **保留常规交互反馈**：不永久覆盖 Naive UI 过渡，也不单独处理抽屉；只在主题切换的短暂窗口内禁用过渡，结束后悬停、聚焦、抽屉开合及 `prefers-reduced-motion` 规则恢复原行为。

## Risks / Trade-offs

- [切换窗口内同时发生的其他过渡会被跳过] → 抑制窗口仅覆盖主题更新到首帧绘制；以整页主题一致性优先，停止切换后交互反馈立即恢复。
- [后台标签页可能延迟帧回调] → 页面不可见时不会产生可见闪烁，类名保留至可见帧清理后恢复过渡，不阻塞主题状态或存储。
- [全局选择器范围过大] → 仅在 `theme-switching` 存续期间生效，且应用全部使用常规 DOM，无 Shadow DOM 漏网场景；单元测试校验状态成对添加与清理。

## Migration Plan

无需数据或接口迁移，已有主题与工作台设置继续按原键恢复。回退时移除临时类名逻辑、全局抑制样式与对应文档和测试即可。
