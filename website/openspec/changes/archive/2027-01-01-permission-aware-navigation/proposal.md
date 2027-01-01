# Proposal

## Why

平台与租户工作空间共用同一套应用外壳，但当前主导航只按 `workspace.scope` 过滤，无法根据 IAM 下发的权限码隐藏无权入口或拦截未授权直达；同时 IAM 登录与切换租户响应已返回工作空间权限码快照，需要前端消费并正确缓存各工作空间的权限码。

## What Changes

- 将工作空间页面收敛为 `workspacePages` 单一清单，路由记录与主导航均由该清单派生，平台入口声明所需权限码，租户概览不要求权限码。
- 会话按工作空间缓存 IAM 登录与 `switch-tenant` 响应下发的 `permissions`：登录归属平台工作空间，切换租户归属目标租户；切回平台恢复平台缓存，响应缺失时清除该工作空间旧缓存并剔除不可见工作空间。
- 主导航与路由守卫按当前工作空间的缓存权限码过滤与拦截未授权直达；首个可访问页面作为回退，无任何可访问页面时进入新增的 `/forbidden` 无访问权限页。
- 补充 `workspacePages` 导航与路由同源、权限过滤、权限缓存与切回恢复、会话恢复校验、无权限页、单元测试、端到端用例、文档与 OpenSpec 规格。

## Capabilities

### New Capabilities

无。

### Modified Capabilities

- `application-navigation`: 增加按工作空间权限码过滤主导航与路由守卫、无权限页回退，以及会话按工作空间缓存与恢复权限码的行为。

## Impact

修改 `website` 的导航清单与路由、认证会话 Store、登录响应解析、导航与工作区切换组件、404 与新增无权限页、样式与测试、README、设计基线、验证记录和 OpenSpec 规格。不修改 IAM 后端（对应改动见 IAM 的 `login-permission-codes` 变更），不新增依赖。
