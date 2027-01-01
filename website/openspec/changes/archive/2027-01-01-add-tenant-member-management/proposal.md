# Proposal

## Why

IAM 后端已经提供租户作用域内的成员列表、添加、状态更新与显式恢复接口，但 website 工作台目前只有平台租户、用户和角色页面，租户工作空间仅显示概览。租户管理员无法在工作台中完成成员关系管理。

## What Changes

- 新增受租户作用域与 `iam:member:read` 权限保护的 `/members` 页面和“成员管理”导航入口；租户工作空间概览继续对全部租户成员可见。
- 对接 `/api/v1/tenant/members` 与 `/api/v1/tenant/members/{member_id}`、`/restore`，支持服务端分页、四态筛选、按用户 ID 添加成员、启用、停用、移除和恢复。
- 已启用成员可停用或移除，已停用成员可启用或移除，已移除成员只能显式恢复；不提供成员硬删除，不修改成员 ID、用户 ID 或租户归属。
- 重复添加与用户不存在关联到用户 ID 字段；状态操作使用独立确认弹窗；补充权限拒绝、请求取消、并发写入保护、错误重试与响应式可访问性。
- 补充类型、API、请求生命周期、表单与浏览器用例，并同步 README、设计基线、页面覆盖、OpenSpec 与验证记录。

## Capabilities

### New Capabilities

- `member-management`: 租户工作空间内的成员查询、添加、启停、移除与恢复管理。

### Modified Capabilities

- `application-navigation`: 租户工作空间新增 `/members` 与“成员管理”入口，按 `iam:member:read` 控制可见性与直达访问；根地址和默认租户首页仍为 `/workspace`。

## Impact

新增成员类型与校验、成员 API 封装、成员生命周期 composable、成员页面与表单组件、导航清单项、权限守卫测试与端到端用例；更新工作台说明、设计基线和项目配置。不新增依赖，不修改 IAM 后端、登录契约、租户概览、成员角色分配或其他平台管理页面。
