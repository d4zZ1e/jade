# Spec Delta

## ADDED Requirements

### Requirement: Operation completion notifications

列表刷新、重试与角色写操作完成后 MUST 通过 Naive UI Message 提示结果，成功结果 MUST NOT 写入页面容器、弹窗或表单内联文字。加载中、空状态、字段与表单错误、页面加载失败、权限加载失败及操作确认 SHALL 保留在容器或弹窗内以维持上下文。

#### Scenario: Refresh and mutation success use Message

- **WHEN** 用户刷新或重试角色列表，或创建、更新资料与权限、启用、停用或删除角色成功
- **THEN** 页面通过 Naive UI Message 显示对应中文成功提示，且不在页面容器或弹窗内追加成功文字

#### Scenario: Failures keep context

- **WHEN** 列表、详情或权限加载失败，提交失败、字段校验未通过或等待启停与删除确认
- **THEN** 错误或确认信息保留在对应容器、表单或弹窗中，不显示成功通知

## MODIFIED Requirements

### Requirement: Server paginated platform role list

页面 MUST 查询真实平台域角色数据并显示角色名称、角色编码、描述、字符串 ID、类型（系统角色／普通角色）、状态及创建时间；支持服务端分页、每页数量及状态筛选，固定按创建时间倒序，不提供排序或搜索筛选控件。切换筛选或每页数量 SHALL 回到第一页，旧请求不得覆盖新结果。加载骨架与按钮 loading SHALL 延迟约 200ms 展示并在展示后至少保留约 300ms，刷新或切换筛选时 MUST 保留已展示的旧列表直到新结果返回或请求失败，快速响应 MUST NOT 闪现骨架或空列表状态。

#### Scenario: Filter and paginate

- **WHEN** 用户切换状态或每页数量后翻页
- **THEN** 显示符合当前查询的服务端结果、正确总数与分页状态

#### Scenario: List error or empty

- **WHEN** 列表为空或查询失败
- **THEN** 分别显示空数据状态或错误及重试入口，不能将失败显示为空数据
