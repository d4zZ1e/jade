# Spec Delta

## ADDED Requirements

### Requirement: Operation completion notifications

列表刷新、重试与租户角色写操作完成后 MUST 通过 Naive UI Message 提示结果，成功结果 MUST NOT 写入页面容器、弹窗或表单内联文字。加载中、空状态、字段与表单错误、页面加载失败、权限加载失败及操作确认 SHALL 保留在容器或弹窗内以维持上下文。

#### Scenario: Refresh and mutation success use Message

- **WHEN** 用户刷新或重试租户角色列表，或创建、更新资料与权限、启用、停用或删除租户角色成功
- **THEN** 页面通过 Naive UI Message 显示对应中文成功提示，且不在页面容器或弹窗内追加成功文字

#### Scenario: Failures keep context

- **WHEN** 列表、详情或权限加载失败，提交失败、字段校验未通过或等待启停与删除确认
- **THEN** 错误或确认信息保留在对应容器、表单或弹窗中，不显示成功通知

## MODIFIED Requirements

### Requirement: Tenant role list and contract validation

页面 MUST 通过 `GET /api/v1/tenant/roles` 查询当前租户全部角色，显示角色名称、编码、描述、字符串 ID、类型、状态与创建时间；SHALL 支持服务端分页、每页数量与状态筛选，固定按创建时间倒序，列表 MUST 包含系统角色与停用角色。切换筛选或每页数量 MUST 回到第一页，旧请求不得覆盖新结果。加载骨架与按钮 loading SHALL 延迟约 200ms 展示并在展示后至少保留约 300ms，刷新或切换筛选时 MUST 保留已展示的旧列表直到新结果返回或请求失败，快速响应 MUST NOT 闪现骨架或空列表状态。响应 MUST 严格校验每个角色的 `tenant_id` 为合法非空 Snowflake 字符串，缺失或非法时不得当作空列表或有效角色展示。空数据与请求失败 MUST 分开展示。

#### Scenario: List all current tenant roles

- **WHEN** 当前租户同时存在系统角色、启用普通角色与停用普通角色
- **THEN** 默认列表展示全部状态的角色，系统角色仅显示受保护说明，普通角色显示编辑、启停与删除入口

#### Scenario: Filter and paginate tenant roles

- **WHEN** 用户切换状态筛选、每页数量或翻页
- **THEN** 页面以对应查询参数请求租户角色列表，并显示服务端返回的当前页、总数与分页状态

#### Scenario: Invalid tenant role response or list failure

- **WHEN** 列表请求失败或响应缺少合法 `tenant_id`、角色字段或分页结构
- **THEN** 页面显示中文错误与重试入口，不将失败或异常响应显示为有效列表
