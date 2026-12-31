# Spec Delta

## MODIFIED Requirements

### Requirement: Minimal tenant account form

表单 SHALL 只提供租户、用户名、密码三个输入字段与一个登录按钮，均有可见中文标签和必填提示。租户和用户名去除首尾空白后 MUST 非空；第三个字段 MUST 非空并按输入原样保留。应用 MUST 默认遮挡密码，支持粘贴与密码管理器，不能因前端展示而写入持久化存储或日志。密码输入框右侧 MUST 提供显隐切换按钮，支持指针与键盘操作并随当前状态提供中文可访问名称；切换 MUST 保留已输入值且不得触发表单提交，登录处理中 MUST 与输入框同步禁用。校验信息 MUST 仅显示在对应输入框下方，不得在表单顶部或结果区重复显示。输入框 MUST 保持 48px 高度与 16px 字号，输入文字、占位提示与左侧图标 MUST 垂直居中对齐于同一中线。

#### Scenario: Required fields are missing

- **WHEN** 用户提交空表单或仅含空白的租户、用户名
- **THEN** 不启动模拟处理，各字段的中文错误仅显示在对应输入框下方，不渲染表单顶部摘要；解除禁用后聚焦首个无效字段，单错聚焦对应字段，已填输入保留

#### Scenario: Field loses focus with an error

- **WHEN** 用户使必填字段失焦且校验未通过
- **THEN** 错误文案只显示在该输入框下方，不重复出现在结果区；辅助技术可通过隐藏播报获知错误

#### Scenario: Input content aligns with prefix icon

- **WHEN** 用户查看占位提示或在登录输入框中输入内容
- **THEN** 输入文字、占位提示与左侧图标保持同一垂直中线，控件高度为 48px、文字字号为 16px，不出现偏上或偏下

#### Scenario: Password remains unchanged

- **GIVEN** 用户输入非空密码且包含首尾空格
- **WHEN** 用户提交合法表单
- **THEN** 租户与用户名按去除首尾空白后的值处理，密码按原始内容处理，不自动去除空格

#### Scenario: Toggle password visibility

- **GIVEN** 密码输入框已有输入
- **WHEN** 用户点击或使用键盘激活密码输入框右侧的显隐切换按钮
- **THEN** 密码在遮挡与明文之间切换，输入值保持不变，按钮图标与中文可访问名称同步更新，再次切换恢复遮挡

#### Scenario: Toggle keeps input and does not submit

- **GIVEN** 用户仅操作密码显隐切换按钮
- **WHEN** 用户在显示与隐藏状态之间切换
- **THEN** 不触发表单校验、提交或结果播报，不改变密码原值及其当前密码自动填充语义

#### Scenario: Toggle disables during busy state

- **GIVEN** 登录校验或本地模拟处理正在进行
- **WHEN** 用户尝试操作密码显隐切换按钮
- **THEN** 切换按钮与密码输入框同步禁用，处理完成或失败后恢复可用
