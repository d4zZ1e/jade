# Spec Delta

## ADDED Requirements

### Requirement: Operation completion notifications

列表刷新、重试与成员写操作完成后 MUST 通过 Naive UI Message 提示结果，成功结果 MUST NOT 写入页面容器、弹窗或表单内联文字。加载中、空状态、字段与表单错误、页面加载失败及操作确认 SHALL 保留在容器或弹窗内以维持上下文。

#### Scenario: Refresh and mutation success use Message

- **WHEN** 用户刷新或重试成员列表，或添加、启用、停用、移除或恢复成员成功
- **THEN** 页面通过 Naive UI Message 显示对应中文成功提示，且不在页面容器或确认弹窗内追加成功文字

#### Scenario: Failures keep context

- **WHEN** 列表加载或提交失败、字段校验未通过或等待成员状态确认
- **THEN** 错误或确认信息保留在对应容器、表单或弹窗中，不显示成功通知

## MODIFIED Requirements

### Requirement: Server paginated tenant member list

页面 MUST 查询当前租户的真实成员数据并显示用户 ID、成员 ID、状态、创建时间与更新时间；支持服务端分页、每页数量及全部／已启用／已停用／已移除状态筛选，固定按创建时间倒序，不提供排序控件。切换状态或每页数量 SHALL 回到第一页，旧请求不得覆盖新结果，页码越界 MUST 回退到有效页。加载骨架与按钮 loading SHALL 延迟约 200ms 展示并在展示后至少保留约 300ms，刷新或切换筛选时 MUST 保留已展示的旧列表直到新结果返回或请求失败，快速响应 MUST NOT 闪现骨架或空列表状态。列表 MUST NOT 由客户端提交 `tenant_id`，作用域只来自当前可信租户工作空间。

#### Scenario: Filter and paginate

- **WHEN** 用户切换状态或每页数量并翻页
- **THEN** 请求携带对应查询参数与默认创建时间倒序，页面显示符合筛选的服务端结果、正确总数与分页状态

#### Scenario: List error or empty

- **WHEN** 列表为空或查询失败
- **THEN** 分别显示对应空数据状态、当前筛选空状态或错误及重试入口，不能将失败显示为空数据

#### Scenario: Stale list response

- **WHEN** 用户快速切换筛选或翻页，较早请求晚于新请求返回
- **THEN** 较早请求被取消或忽略，不覆盖最新列表、总数或加载状态

### Requirement: Member interaction accessibility and theming

成员页面 MUST 保持可见焦点、键盘操作、关联字段错误、语义表格区域与可访问名称；添加与确认弹窗 MUST 支持键盘关闭并恢复触发焦点；状态与动作反馈 MUST 保留文字而不仅依赖颜色；浅色、深色以及减少动态效果设置下 MUST 保持可读、可操作且布局稳定。

#### Scenario: Keyboard dialog flow

- **WHEN** 用户聚焦“添加成员”并通过键盘打开弹窗、按 Escape 关闭
- **THEN** 打开后不自动聚焦用户 ID 输入，关闭后焦点返回“添加成员”按钮

#### Scenario: Responsive and theme matrix

- **WHEN** 用户在浅色／深色主题、减少动态效果和 375 至 1920 CSS px 视口及横屏尺寸下使用成员页
- **THEN** 双卡片布局、状态标签、表格操作与弹窗保持可读可用，整页无横向溢出
