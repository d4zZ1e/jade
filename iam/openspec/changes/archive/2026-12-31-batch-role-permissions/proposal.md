# Proposal

## Why

角色权限授予接口此前一次只接受单个 `permission_code`，调用方在创建角色并绑定多个权限时需要循环发起多次请求，不仅增加往返开销，也容易因中途失败产生部分绑定成功的结果。需要让接口直接接收权限列表，在一个事务内完成整批校验与绑定。

## What Changes

- `POST /api/v1/tenant/roles/{role_id}/permissions` 与 `POST /api/v1/platform/roles/{role_id}/permissions` 的请求体改为必填非空的 `permission_codes` 字符串数组，并继续拒绝未知字段。
- 批量授予按首次出现顺序对权限码去重；空列表返回 `ROLE.VALIDATION_FAILED`；成功返回 `PermissionArraySuccess` 权限数组，不再返回单权限响应及 `Location`。
- 服务层新增批量授予方法并保留原单权限方法作为兼容入口；在单一事务中锁定角色、批量读取 active 权限、逐项校验作用域、写入缺失关系，并只为实际新增关系写成功审计；任一权限非法或写入／审计失败则整批回滚。
- 资源仓储新增按权限码批量读取 active 权限的查询并在事务接口中暴露；同步 OpenAPI、授权文档、HTTP 测试与 OpenSpec 主规格。

## Capabilities

### New Capabilities

无。

### Modified Capabilities

- `api-contracts`：角色权限授予请求改为必填非空 `permission_codes` 数组，成功响应返回去重后的权限数组。
- `authorization-administration`：角色权限授予按列表整批原子处理、按首次出现去重、幂等并仅在新增关系时写审计。

## Impact

影响角色 DTO／Handler／Router、角色应用服务、资源仓储与事务接口、OpenAPI、授权文档及相关测试。不新增数据库迁移或依赖；撤销接口、权限目录与角色资料接口保持不变。
