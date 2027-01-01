# Proposal

## Why

租户成员页已经支持成员查询、添加、启停、移除与恢复，但成员的角色分配仍无法在工作台查看和调整。IAM 已提供租户域的成员角色列出、分配与取消接口，以及租户角色目录读取接口；租户管理员需要在当前可信租户作用域内完成成员授权管理，而不跨租户操作或修改平台角色。

## What Changes

- 在 `/members` 成员列表每个成员行增加受权限控制的“角色”入口与“成员角色”弹窗，展示目标成员的用户 ID、成员 ID、状态、已分配角色与可分配租户角色。
- 对接 `GET /api/v1/tenant/members/{member_id}/roles`、`PUT/DELETE /api/v1/tenant/members/{member_id}/roles/{role_id}`，并通过 `GET /api/v1/tenant/roles` 分页加载当前租户全部 active 角色作为可分配目录；角色作用域只来自当前可信租户工作空间。
- 支持查看已分配角色、分配未分配的 active 租户角色、逐条确认取消已分配角色；系统角色可以正常分配与取消，停用或已移除成员可以查看和取消已有角色但不能分配新角色。
- 权限按快照控制入口与只读状态：成员页继续要求 `iam:member:read`，角色入口需要 `iam:role:read`，分配与取消需要 `iam:role:assign`；权限码快照缺失时按范围展示并以后端逐请求授权为准。
- 补充成员角色 API 校验与错误映射、请求生命周期 composable、成员页弹窗与行内操作、单元测试、端到端用例及设计／规格／验证文档。

## Capabilities

### New Capabilities

- `member-role-management`: 租户成员角色的查看、分配、取消、权限控制、失败恢复与可访问性约束。

### Modified Capabilities

- `member-management`: 明确成员状态操作与成员角色入口的边界，成员行新增角色入口，停用／已移除成员仍可查看与取消既有角色。

## Impact

新增成员角色 API 封装、composable、弹窗组件与成员页行内入口，补充单元与端到端测试；更新 README、设计基线、页面覆盖、OpenSpec 配置与验证记录。不新增路由或导航项，不新增依赖，不修改 IAM 后端、租户角色定义 CRUD、平台角色页或其他平台管理页面。
