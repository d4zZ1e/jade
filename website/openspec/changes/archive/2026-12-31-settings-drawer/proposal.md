# Proposal

## Why

工作台已具备基础主题模式与固定布局，但用户无法在工作现场集中调整配色、圆角及顶栏、面包屑、侧边栏、底栏和动画等外观偏好。新增设置抽屉，让常用外观与框架参数可即时预览、持久保存，并在隐藏框架元素后仍保留恢复入口。

## What Changes

- 点击工作台顶栏“设置”打开右侧抽屉，提供“主题设置”与“框架布局”两个 Tabs，并支持键盘切换、Escape 与关闭按钮及焦点恢复。
- 主题设置提供仅图标的 `light`／`dark`／`system` 模式、6 组 Naive UI 风格预设配色与 0–20px 圆角 Slider。
- 框架布局提供顶栏高度与显示、面包屑与图标、侧边栏宽度／折叠宽度／折叠后菜单名、底栏显示／固定／高度／版权文案与动画类型。
- 动画类型同步作用于工作台页面切换和设置抽屉 Tabs 切换；减少动态效果时直接切换。
- 隐藏顶栏后保留悬浮设置入口；固定底栏时入口自动避让；全部偏好即时生效并持久化。

## Capabilities

### New Capabilities

无。

### Modified Capabilities

- `appearance-preferences`：增加预设配色、圆角、工作台布局偏好与动画类型的选择、持久化、安全回退及减少动态效果要求。
- `application-navigation`：增加设置抽屉入口与焦点恢复、侧栏可调尺寸、面包屑显示、顶栏与底栏显隐、底栏定位及隐藏顶栏后的设置入口要求。

## Impact

- `src/components/SettingsDrawer.vue`、`src/stores/settings.ts`：抽屉结构、交互、偏好状态与持久化。
- `src/layouts/AppLayout.vue`、`src/components/AppNavigation.vue`、`src/components/motion/MotionPage.vue`、`src/theme/tokens.ts`、`src/theme/motion.ts`：布局尺寸、主题语义变量、页面与设置标签动效接入。
- 页面与示例控件圆角引用、设置页与 README／设计基线／验收记录同步。
- `tests/unit/settings.test.ts`、`tests/e2e/settings-drawer.spec.ts` 及已有导航、Provider 回归用例。
- 仅修改 `website`，不新增依赖或后端能力。
