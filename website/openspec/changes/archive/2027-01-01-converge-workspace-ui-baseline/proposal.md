# Proposal

## Why

工作台、登录页与工作空间选择页之间仍存在主题和外观分叉，工作空间内容页依赖逐页配置铺满宽度；操作成功反馈散落在页面或弹窗内联文字中，异步加载会在快速响应时闪现骨架，弹窗和抽屉打开会自动聚焦内部控件。设计基线已明确这些交互规则，需要让当前实现完整收敛并补齐回归验证。

## What Changes

- 工作空间路由统一强制铺满 Content，移除逐页 `fullWidth` 开关；顶部搜索框改用共享 `--radius-control` 圆角；同步更新设计基线、页面覆盖与 README。
- 设置抽屉的主题模式、配色预设与圆角同时作用于工作台、登录页和工作空间选择页，保持主题持久化与系统主题跟随规则不变。
- 引入全局 Naive UI `NMessageProvider` 与操作完成通知组合式封装，将列表刷新与重试、创建、编辑、启停、删除、成员角色分配与取消、登录、进入或切换工作空间及退出登录的成功反馈统一改为 Message；容器内继续保留加载、空状态、错误与确认上下文。
- 所有弹窗和抽屉显式关闭自动聚焦，异步详情就绪后不再手动聚焦；仍保留键盘圈定、显式校验错误聚焦与关闭后的触发入口焦点恢复。
- 页面级异步加载延迟约 200ms 展示并在展示后至少保留约 300ms；刷新已有数据时保留旧列表或旧总览，仅在无数据时显示骨架，刷新失败在保留内容上方显示错误与重试。
- 按 UI 设计基线补齐触屏 44px 目标、控件外框波纹、工作空间选项高度，移除遗留侧栏装饰块，并补充端到端回归断言。

## Capabilities

### Modified Capabilities

- `appearance-preferences`: 登录页与工作空间选择页继承主题模式、配色和圆角，补充主题持久化、系统跟随与信息密度中的共享外观约束。
- `application-navigation`: 所有工作空间内容页由路由统一强制铺满 Content，登录外壳沿用当前外观，搜索框复用共享控件圆角 token。
- `login-experience`: 登录页与工作空间选择页沿用当前主题、配色与圆角；登录、进入工作空间、切换工作空间和退出登录通过 Naive UI Message 反馈。
- `tenant-management`: 延迟展示加载态、刷新保留旧列表、刷新与写操作使用 Message。
- `user-management`: 延迟展示加载态、刷新保留旧列表、刷新与写操作使用 Message。
- `role-management`: 延迟展示加载态、刷新保留旧列表、刷新与权限写操作使用 Message。
- `tenant-role-management`: 延迟展示加载态、刷新保留旧列表、刷新与权限写操作使用 Message。
- `tenant-overview`: 总览铺满 Content、延迟展示加载态、刷新保留旧总览、刷新与重试使用 Message。
- `member-management`: 延迟展示加载态、刷新保留旧列表、弹窗不自动聚焦内部控件、刷新与写操作使用 Message。
- `member-role-management`: 编辑成员弹窗不自动聚焦内部控件，角色分配与取消分配使用 Message。

## Impact

修改 `src/app/providers/AppProviders.vue`、`src/theme/tokens.ts`、`src/router/navigation.ts`、布局与界面组件、页面 composable 和视图，新增 `src/composables/useDelayedLoading.ts` 与 `src/composables/useOperationMessage.ts`；更新设计文档、README、OpenSpec 规格与测试。不修改 IAM 后端、接口契约、认证模型、依赖或部署配置。
