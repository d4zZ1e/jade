# Proposal

## Why

打开设置抽屉后多次切换浅色与深色主题时，页面根变量立即切换，但 Naive UI 组件与设置抽屉仍执行约 0.3s 的背景色、文字色和边框色过渡，抽屉会短暂停留旧主题底色或中间色，造成闪白与文字不可读。

## What Changes

- 主题实际结果变化时，为根元素临时启用过渡抑制状态，并在 Vue 完成更新且新主题至少渲染一帧后恢复；快速连续切换时重置清理计时，整段切换期间持续抑制过渡。
- 全局样式在过渡抑制期间禁用全部元素及伪元素的 CSS 过渡，使页面、设置抽屉、浮层与组件在同一帧原子切换到目标主题；不改变普通交互过渡、减少动态效果、系统主题跟随与偏好持久化规则。
- 同步语义色彩设计基线、验收记录与 Provider 单元测试。

## Capabilities

### Modified Capabilities

- `appearance-preferences`: 主题切换新增原子更新要求，规定设置抽屉、浮层、文本与组件不得跨主题插值、保留旧底色或出现中间帧。

## Impact

修改 `src/theme/tokens.ts`、`src/styles/global.css`、`tests/unit/providers.test.ts`、`design-system/jade-scaffold/MASTER.md` 与 `docs/verification.md`；不修改主题偏好存储格式、配色与圆角默认值、Naive UI 依赖、接口、认证或部署配置。
