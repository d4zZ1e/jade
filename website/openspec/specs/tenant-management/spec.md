# tenant-management Specification

## Purpose

为具备平台权限的用户提供可直接访问的租户管理页面，完成真实租户数据的分页查询、创建、名称编辑和启停操作，并在权限不足、校验失败、网络异常及并发操作时提供明确反馈和恢复路径。

## Requirements

### Requirement: Protected tenant management entry

应用 SHALL 提供 `/tenants` 与“租户管理”导航，沿用登录守卫、工作台外壳、浅深主题和移动布局。未登录访问 MUST 在登录后返回原地址。

#### Scenario: Open tenants

- **WHEN** 已登录用户从导航或直接地址打开 `/tenants`
- **THEN** 显示租户管理页面、当前导航与对应标题

### Requirement: Full content tenant layout

租户管理页 SHALL 铺满可用内容区宽度，并将筛选条件和租户列表呈现在两个独立卡片中。列表卡片 MUST 填充剩余高度，保留内容区内边距；小屏及长列表允许自然纵向滚动，整页不得横向溢出。

#### Scenario: Wide content and separate cards

- **WHEN** 用户在宽屏或小屏打开租户管理页
- **THEN** 筛选与列表卡片上下独立排列、宽度与内容区一致，宽屏不受默认最大宽度限制，数据较少时列表卡片延伸至内容区底部

### Requirement: Server paginated tenant list

页面 MUST 查询真实租户数据并显示名称、编码、字符串 ID、状态及创建时间；支持服务端分页、每页数量及状态筛选，固定按创建时间倒序，不提供排序筛选控件。切换筛选或每页数量 SHALL 回到第一页，旧请求不得覆盖新结果。加载骨架与按钮 loading SHALL 延迟约 200ms 展示并在展示后至少保留约 300ms，刷新或切换筛选时 MUST 保留已展示的旧列表直到新结果返回或请求失败，快速响应 MUST NOT 闪现骨架或空列表状态。

#### Scenario: Filter and paginate

- **WHEN** 用户切换状态或每页数量后翻页
- **THEN** 显示符合当前查询的服务端结果与正确总数

#### Scenario: List error or empty

- **WHEN** 列表为空或查询失败
- **THEN** 分别显示空数据状态或错误及重试入口，不能将失败显示为空数据

### Requirement: Create tenant

用户 SHALL 通过必填编码与名称创建默认启用的租户。编码在去除首尾空白并转 ASCII 小写后 MUST 为 3–64 个字符，匹配 `^[a-z0-9][a-z0-9._-]{2,63}$`；名称去除首尾空白后 MUST 为 1–128 个字符。提交期间 MUST 防止重复操作。

#### Scenario: Successful creation

- **WHEN** 用户提交有效编码和名称且服务端创建成功
- **THEN** 弹窗关闭，播报成功并重新查询第一页

#### Scenario: Invalid or duplicate code

- **WHEN** 字段不合法或服务端返回编码冲突
- **THEN** 显示对应字段错误并保留输入，用户可修改后重试

### Requirement: Edit tenant name

用户 SHALL 编辑租户名称，编码和 ID MUST 不可修改。页面 MUST 读取最新详情后开放编辑，并只提交名称；失败时保留输入并提供恢复路径。

#### Scenario: Edit name

- **WHEN** 用户打开编辑并提交有效名称
- **THEN** 仅修改该租户名称，成功后刷新当前列表

#### Scenario: Detail unavailable

- **WHEN** 编辑详情查询失败
- **THEN** 显示错误与重试入口，不允许提交未加载的数据

### Requirement: Confirm tenant status change

启用和停用 SHALL 先显示目标租户与动作确认，确认后只提交 `active` 或 `disabled`。取消 MUST 不发送更新；成功后 MUST 刷新当前筛选，若页码越界则回退至有效页。

#### Scenario: Confirm or cancel status update

- **WHEN** 用户确认或取消启停弹窗
- **THEN** 确认时仅更新目标状态并刷新，取消时不改变服务端数据

### Requirement: Recoverable authorized operations

所有租户请求 MUST 复用令牌注入及 401 刷新机制；403 MUST 显示权限不足且不得当作空数据或触发刷新。页面离开后 MUST 取消请求，不出现延迟通知；长表格 SHALL 在具名且键盘可操作的局部区域滚动，表单错误关联字段且支持键盘操作。

#### Scenario: Permission denied or request failure

- **WHEN** 查询或提交遇到 403、404、429 或服务错误
- **THEN** 显示相应中文说明及适用的重试方式，失败提交保留输入

#### Scenario: Leave during request

- **WHEN** 用户在请求未完成时离开页面
- **THEN** 请求被取消，旧结果不覆盖新页面且不产生成功通知

### Requirement: Operation completion notifications

列表刷新、重试与租户写操作完成后 MUST 通过 Naive UI Message 提示结果，成功结果 MUST NOT 写入页面容器、弹窗或表单内联文字。加载中、空状态、字段与表单错误、页面加载失败及操作确认 SHALL 保留在容器或弹窗内以维持上下文。

#### Scenario: Refresh and mutation success use Message

- **WHEN** 用户刷新或重试租户列表，或创建、编辑名称、启用或停用租户成功
- **THEN** 页面通过 Naive UI Message 显示对应中文成功提示，且不在页面容器或弹窗内追加成功文字

#### Scenario: Failures keep context

- **WHEN** 列表加载或提交失败、字段校验未通过或等待启停确认
- **THEN** 错误或确认信息保留在对应容器、表单或弹窗中，不显示成功通知
