# Spec Delta

## MODIFIED Requirements

### Requirement: 授权管理 API 资源与权限元数据

角色、权限目录和角色关系端点 MUST 声明精确的操作策略与 `namespace:resource:action` 权限码，响应只含白名单字段。列表 MUST 使用现有分页 envelope、稳定排序和租户作用域；角色响应 MUST 暴露正 `version`，PATCH 请求体与 DELETE 查询 MUST 携带当前 `version`，过期版本返回 412 `ROLE.VERSION_CONFLICT`。角色权限授予请求 MUST 使用必填非空 `permission_codes` 字符串数组而非单个权限字段，成功响应 MUST 返回与请求去重结果对应的权限数组。

#### Scenario: 授权管理路径与权限

- **WHEN** 检查 OpenAPI 与真实路由的 `x-route-policy`、`x-permission`
- **THEN** 租户角色读写分别声明 `iam:role:read`、`iam:role:create`、`iam:role:update`、`iam:role:delete`，授予/撤销声明 `iam:permission:grant`、`iam:permission:revoke`，成员角色分配声明 `iam:role:assign`；平台对应使用 `platform:role:read`、`platform:role:create`、`platform:role:update`、`platform:role:delete`、`platform:role:assign`、`platform:permission:read`、`platform:permission:grant`、`platform:permission:revoke`，目录读取使用 `iam:permission:read`、`platform:permission:read` 或 `platform:resource:read`

#### Scenario: 角色分页与冲突

- **WHEN** 租户分页查询角色、提交重复角色编码、过期版本或删除仍有成员分配的非系统角色
- **THEN** 列表只统计当前租户且排序稳定；冲突分别返回 409 `ROLE.CODE_CONFLICT`、412 `ROLE.VERSION_CONFLICT`、409 `ROLE.IN_USE`，不产生部分变更
