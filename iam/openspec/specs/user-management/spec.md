# user-management Specification

## Purpose

为平台管理员提供全局用户的创建、查询、更新与启停契约，使用统一 Snowflake 标识、规范化唯一字段和可审计事务；用户资料与任何凭据材料必须保持彻底分离。

## Requirements

### Requirement: 全局用户模型与唯一性
用户 MUST 是全局身份，包含正 Snowflake id、规范化唯一 username、规范化唯一 email、可为空 display_name、active/disabled status、created_at 与 updated_at。用户记录 MUST NOT 包含密码、哈希、Token 或其他凭据材料；username 创建后不可修改，且不提供用户硬删除。

#### Scenario: 创建与规范化
- **WHEN** 平台管理员以带首尾空白和混合大小写的 username、email 及合法 display_name 创建用户
- **THEN** 返回 HTTP 200、Location 与统一成功信封 `{"code":200,"message":"success","data":...,"request_id":"<uuid-v7>"}`，username 和 email 以小写规范形式保存，status 为 active，id 为十进制字符串

#### Scenario: 唯一性与非法输入
- **WHEN** 创建与现有用户仅大小写或首尾空白不同的 username 或 email，或提供非法 username、email、超长 display_name
- **THEN** 分别返回 409 `USER.USERNAME_CONFLICT` / `USER.EMAIL_CONFLICT` 与 422 `USER.VALIDATION_FAILED` 的统一错误响应信封（简短 message、`data:null`、可信 request_id），字段校验明细仅写入日志且不在响应返回 errors 字段；数据库不产生部分用户

#### Scenario: 不提供硬删除
- **WHEN** 客户端对用户资源发送 DELETE
- **THEN** 返回 405 并保留用户与关联凭据，不存在物理删除路径

### Requirement: 用户查询与分页
平台 MUST 提供用户列表和单用户查询；列表 MUST 支持 page、page_size、status 过滤和白名单排序，默认按 id 排序并始终附加 id 作为稳定次序。列表 MUST 使用统一分页信封（`data` 为数组并保留顶层 `pagination`），分页字段和总数 MUST 与现有 API 契约一致，响应 MUST 仅包含用户白名单字段。

#### Scenario: 查询与分页边界
- **WHEN** 请求合法分页、按 status 过滤、按 username/email/status/created_at/updated_at 排序，或提供零页、超限 page_size、未知排序
- **THEN** 合法请求返回稳定顺序、正确 total/total_pages/has_next 的列表，非法分页或排序在查询前返回 422 统一错误信封并记录字段校验日志

#### Scenario: 用户不存在
- **WHEN** 查询不存在的用户 id
- **THEN** 返回 404 统一错误响应信封、稳定 `USER.NOT_FOUND` code、简短 message 与可信 request_id

### Requirement: 用户更新与启停
PATCH MUST 仅允许更新 email、display_name 和 status，并 MUST 采用缺失/显式 null/实际值三态语义：缺失保持原值，display_name 为 null 清空，email 为 null 或 username 被修改时拒绝。status 只允许 active 与 disabled；停用 MUST 保留用户及凭据记录。

#### Scenario: 三态与不可变字段
- **WHEN** 对一个用户分别提交省略 display_name、display_name:null、新的 display_name、email:null 和新的 username
- **THEN** 分别保持原值、清空、更新、以 422 拒绝 email:null，并以 400 拒绝不在可写 schema 中的 username 字段且不产生更新

#### Scenario: 停用与恢复
- **WHEN** 平台管理员将 active 用户改为 disabled 后再恢复为 active
- **THEN** 响应反映对应状态且记录始终存在，关联凭据的元数据不被删除或改写

### Requirement: 平台路由默认拒绝与权限
全部用户管理路由 MUST 位于 `/api/v1/users`，显式声明 `Platform` 策略，并通过平台域 allow-only 授权：读取 MUST 使用 `platform:user:read`，创建 MUST 使用 `platform:user:create`，更新 MUST 使用 `platform:user:update`，缺失显式授权即拒绝。任何客户端自定义身份 Header、平台租户角色或 `X-Tenant-ID` 都不得替代已验证的平台主体和独立平台权限。

#### Scenario: 未认证与越权无副作用
- **WHEN** 对创建或更新接口提交伪造 Bearer、`X-Tenant-ID` 或缺少所需平台权限的主体
- **THEN** 返回 401 或 403，Handler 与数据库写入均不执行

#### Scenario: 已验证平台主体可管理
- **WHEN** active 全局用户具有 active 平台角色且被显式授予所需的 `platform:user:read`、`platform:user:create` 或 `platform:user:update` 权限
- **THEN** 用户读写接口按声明策略执行并保留可信 `request_id`；仅有租户角色或普通登录 Token 不获得该能力

### Requirement: 用户管理审计与原子事务
用户创建、更新和启停成功时 MUST 在同一 SQLx 事务与同一连接内写入业务数据和成功审计；审计或业务写入失败 MUST 全部回滚。失败事件 MUST 在回滚后独立持久化，审计 payload MUST 只包含用户 id、动作和 status 等白名单标量，不得包含 email、display_name 或凭据。

#### Scenario: 审计失败回滚业务
- **WHEN** 在真实 PostgreSQL 中使成功审计写入失败后创建或更新用户
- **THEN** 用户记录不存在或保持原值，接口返回失败，不出现业务已提交而审计缺失的状态

#### Scenario: 冲突失败审计独立持久化
- **WHEN** 创建用户因唯一约束或业务校验失败并完成回滚
- **THEN** 失败审计以稳定失败原因独立持久化，且不包含原始数据库错误或敏感字段
