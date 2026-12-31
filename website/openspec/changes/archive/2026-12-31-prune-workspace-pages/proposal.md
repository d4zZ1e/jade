# Proposal

## Why

工作台已具备真实租户管理能力，开发起点、组件示例和独立偏好设置页面不再属于当前产品范围。按用户要求移除这些页面及专用代码，让导航和默认入口聚焦租户管理。

## What Changes

- 主导航仅保留租户管理，根地址及默认登录落点进入 `/tenants`；旧页面地址显示 404，可返回租户管理。
- 删除 HomeView、ExamplesView、SettingsView，以及专用演示组件、模拟请求、计数状态、动效封装、样式、图标和对应测试。
- 保留登录、404、租户 API/页面、共享外壳和仍被使用的全局设置抽屉。
- 移除仅供反馈示例使用的消息/对话框 Provider，保留中文 Naive UI 与主题配置。
- 更新当前文档和基线，历史验收与已归档规格保留记录。

## Capabilities

### New Capabilities

无。

### Modified Capabilities

- `application-navigation`: 唯一租户导航、默认入口与旧地址恢复。
- `component-examples`: 移除全部演示能力及对应实现。
- `appearance-preferences`: 外观入口改为全局抽屉，移除示例消息/对话框能力，保留实际业务反馈与本地化。

## Impact

涉及 Router、默认登录返回、页面/专用组件清理、文档和测试。无后端或依赖版本变更；`@vueuse/core` 是仍使用的 motion-v 的 peer 依赖，继续保留。
