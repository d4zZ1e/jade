# api-contracts Specification

## Purpose

为客户端提供稳定、可机器识别且不暴露内部细节的 API 契约，使正常响应、参数错误和中间件异常具有一致语义。通过精确序列化与文档一致性，避免大整数、分页和部分更新中的兼容性问题。

## Requirements

### Requirement: 路由与 HTTP 语义
API MUST 使用 `/api/v1/auth`、`/api/v1/users`、`/api/v1/platform`、`/api/v1/tenant`、`/api/v1/me` 命名空间，内部接口使用 `/internal/v1`，资源复数 kebab-case。HTTP 方法与状态 MUST 对应操作语义，破坏性变更升级版本。开放的业务端点 MUST 与 OpenAPI 和实际路由清单一致；本阶段仅开放健康检查、`/api/v1/auth/login`、`/api/v1/auth/refresh` 与 `/api/v1/users` 下已声明的平台用户及凭据管理端点，其他 IAM CRUD 与未声明的认证端点不得提前注册。

#### Scenario: 成功响应和无内容
- **WHEN** 测试路由返回查询、创建、异步受理或删除成功
- **THEN** 分别使用 200、201、202、204，201 可带 Location，204 不含 JSON body；普通成功格式为 data 与 request_id，空列表 data 为 []

#### Scenario: 仅开放已声明的平台管理范围
- **WHEN** 检查当前版本实际路由与 OpenAPI paths
- **THEN** 除健康探针外仅新增 `/api/v1/auth/login`、`/api/v1/auth/refresh`、`/api/v1/users` 与 `/api/v1/users/{user_id}/credentials/password` 相关端点，不注册注册、登出、Token 撤销、租户、角色或其他尚未实现的 IAM CRUD

### Requirement: 统一 Problem Details
除健康探针错误不含 request_id 外，全部错误 MUST 使用 `application/problem+json`，包含 type、title、status、detail、稳定 MODULE.ERROR_NAME code 与可信 request_id，字段错误含 errors。错误 MUST 使用正确 HTTP 状态，覆盖 400/401/403/404/405/409/412/413/415/422/429/500/503/504；401 按方案携带 WWW-Authenticate，405 保留 Allow。

#### Scenario: 提取器及兜底错误
- **WHEN** Json/Query/Path 拒绝、未知路由、方法错误、中间件拒绝或内部异常
- **THEN** 都符合相同契约，格式错误 400、字段校验 422、媒体类型 415，不泄露数据库错误、连接串或堆栈

#### Scenario: 数据库错误映射
- **WHEN** 出现已知唯一约束 23505、外键约束 23503、连接不可用或未知数据库错误
- **THEN** 按已登记约束转换稳定冲突/校验错误，连接故障可为 503，未知错误为通用 500，不按客户端可控原文判断错误

### Requirement: DTO 序列化与校验
Request DTO、Response DTO、领域实体和 SQL Row MUST 分离，凭证模型不得直接返回。ID MUST 是合法正十进制字符串，时间 MUST 为 RFC3339 UTC，枚举为 snake_case；金额为十进制字符串或最小单位整数。字段 MUST 验证长度、范围、枚举和业务约束。

#### Scenario: 敏感字段和非法输入
- **WHEN** 对含凭证的数据库模型构造响应或收到超长/非法枚举字段
- **THEN** 响应仅含白名单 DTO 字段，非法输入在服务执行前拒绝

### Requirement: PATCH 三态
部分更新 MUST 区分缺失、不为空的实际值和显式 null；是否允许清空 MUST 由字段规则确定，不得将缺失与 null 合并。

#### Scenario: 三种更新
- **WHEN** 测试请求分别省略 name、提供 name:null、提供新值
- **THEN** 分别保持原值、按规则清空或拒绝、更新为新值

### Requirement: 分页排序
分页 MUST 默认 page=1、page_size=20，page_size 范围 1～100；排序字段和方向 MUST 使用白名单且稳定排序附加唯一 ID。offset MUST 检查溢出和上限；数据和 count MUST 使用相同租户条件。列表 MUST 返回 page、page_size、total、total_pages、has_next。

#### Scenario: 边界及稳定排序
- **WHEN** 请求零页、超大页码、未知排序，或多个记录具有相同排序值
- **THEN** 非法值返回字段校验错误，不溢出；合法查询以 ID 保持顺序稳定，total 仅统计当前租户的记录

### Requirement: OpenAPI 与 Header 契约
OpenAPI 3.1 MUST 覆盖全部实际路由、DTO、错误、分页、安全分类与相关 Header；ID schema 必须为 string。文档 MUST 区分公共和受保护路由，生产 Swagger UI 关闭或独立鉴权，兼容性新增字段不得改变既有语义。

#### Scenario: 文档一致性检查
- **WHEN** 对路由清单与 OpenAPI paths、方法、安全声明进行验收
- **THEN** 无遗漏或虚构已实现业务路由，Authorization、Content-Type、Accept、Accept-Language、X-Request-ID、X-Tenant-ID、traceparent 的相关语义有明确说明
