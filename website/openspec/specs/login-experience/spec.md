# login-experience Specification

## Purpose

为用户提供清晰、专注且可操作的登录入口，以蓝白双栏卡片展示产品简介和租户账号表单，并在提交过程中同步反馈忙碌状态、锁定输入和防止重复处理，使未接入认证服务时也能准确演示完整交互。

## Requirements

### Requirement: Centered split login card

登录页 SHALL 使用蓝白配色，在空间充足时将登录卡片水平与垂直居中。桌面卡片 MUST 分左右两栏，左侧为品牌简介与非交互设计点缀，右侧为登录表单；小屏 MUST 按简介、表单顺序堆叠。内容超出视口时 MUST 可自然纵向滚动且无整页横向溢出。

#### Scenario: Desktop split layout

- **WHEN** 用户在 1440 CSS px 宽视口打开登录页
- **THEN** 卡片居中显示，简介位于左侧、表单位于右侧，字段和主操作完整可见

#### Scenario: Small screen and landscape reflow

- **WHEN** 用户在 375 CSS px 宽视口、812×375 横屏或 200% 缩放下查看登录页
- **THEN** 简介和表单按可用空间重排，主要操作可通过自然纵向滚动到达，页面不横向溢出

### Requirement: Static card presentation

登录卡片 MUST 不使用外框线，静止时以柔和阴影与页面背景区分。鼠标移入、移出或悬停卡片 MUST NOT 引起位移、阴影、边框或其他视觉变化。键盘焦点进入卡片时，卡片 SHALL 仅轻微增强阴影并将清晰反馈留给字段自身，不改变表单布局或移动焦点；减少动态效果启用时 MUST 取消非必要过渡与动画，保留静态阴影和字段焦点边框。

#### Scenario: Pointer enters and leaves

- **WHEN** 用户将鼠标移入卡片后再移出
- **THEN** 卡片不显示外描边，位置、阴影和外观全程保持不变，输入内容和页面滚动位置保持不变

#### Scenario: Keyboard and reduced motion

- **GIVEN** 用户启用减少动态效果
- **WHEN** 用户用键盘聚焦卡片内字段
- **THEN** 字段焦点边框与卡片静态阴影仍清晰可见，卡片不发生位移或过渡，输入框不播放扩散动画

### Requirement: Control outline ripple feedback

登录表单输入框与提交按钮 MUST 沿用全局控件外框波纹基线：聚焦或按压时从边框向外扩散两层渐隐水波纹。普通输入框与按钮 MUST 使用主色，错误字段 MUST 使用错误语义色。输入框 2px 焦点边框与按钮 2px 焦点外圈 MUST 始终可见且与相邻背景对比度至少 3:1；水波纹 MUST 仅为瞬态装饰，不影响布局、不拦截指针，也不承载唯一焦点识别。减少动态效果启用时 MUST 关闭水波纹动画并保留静态焦点反馈。

#### Scenario: Field receives focus

- **WHEN** 用户用鼠标或键盘聚焦任一登录输入框
- **THEN** 输入框显示 2px 蓝色焦点边框并播放向外扩散的渐隐水波纹，全局偏移焦点外圈不叠加，表单布局不位移

#### Scenario: Submit button receives focus

- **WHEN** 用户用键盘聚焦登录按钮
- **THEN** 按钮保留 2px 焦点外圈并播放与输入框一致的两层蓝色外框波纹，布局不位移

#### Scenario: Invalid field receives focus

- **GIVEN** 字段校验失败并显示行内错误
- **WHEN** 提交后焦点回到该无效字段
- **THEN** 焦点边框与水波纹使用错误语义色，错误文案仍位于该输入框下方

#### Scenario: Reduced motion focus

- **GIVEN** 用户启用减少动态效果
- **WHEN** 用户聚焦输入框
- **THEN** 水波纹不播放扩散动画，2px 焦点边框与按钮焦点外圈保持可见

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

### Requirement: Atomic busy state and duplicate submission prevention

用户点击登录或按 Enter 提交时，表单 MUST 立即显示按钮 loading 和“登录中”反馈，同时禁用租户、用户名、密码和登录按钮。校验等待与异步处理期间的所有重复提交 MUST 被忽略；仅在本次处理结束后恢复操作，不能出现可再次提交但前次处理尚未结束的状态。

#### Scenario: Submit valid credentials

- **GIVEN** 三个必填字段已填写
- **WHEN** 用户点击登录
- **THEN** 按钮显示 loading，三个字段和按钮同时禁用，页面可感知地播报登录中状态，处理完成后统一恢复

#### Scenario: Repeated click and Enter

- **GIVEN** 一次提交正在校验或处理
- **WHEN** 用户重复点击登录、按 Enter 或再次触发表单提交
- **THEN** 不启动第二次校验或模拟处理，已有 loading 与禁用状态保持一致

#### Scenario: Validation fails

- **WHEN** 本次提交未通过必填校验
- **THEN** loading 结束、所有字段及按钮恢复可用，焦点移至首个无效字段，所有错误只在对应输入框下方显示，用户可以修正并重新提交

### Requirement: Honest completion and recoverable failure

本次登录 SHALL 仅演示本地异步交互。处理完成 MUST 明确反馈“登录交互已完成，待接入认证服务”，不创建会话或跳转为已登录页面；处理失败 MUST 提供中文重试指引并恢复表单，保留当前输入。离开登录页 MUST 取消未完成操作，禁止过期结果出现在其他页面。

#### Scenario: Local demonstration completes

- **WHEN** 合法表单的本地模拟处理完成
- **THEN** 显示待接入认证服务的说明，不宣称认证成功、不发送凭据，表单恢复且输入保留

#### Scenario: Processing fails and user retries

- **WHEN** 模拟处理被测试为异常失败
- **THEN** 显示登录处理未完成及重试指引，输入不丢失，用户可再次提交

#### Scenario: Leave while pending

- **GIVEN** 本次提交尚未结束
- **WHEN** 用户离开登录页
- **THEN** 未完成操作被取消，不在目标页面出现迟到反馈，重新进入登录页时表单可操作且不保留上次密码

### Requirement: Accessible login feedback

登录页 MUST 提供语义化主内容、跳转链接、可见焦点及关联字段的错误描述。正文对比度 MUST 至少 4.5:1，有意义的控件边界及焦点至少 3:1，主要操作至少 44×44 CSS px。忙碌与完成结果 MUST 有可感知的文字反馈，播报不得被忙碌容器延迟隐藏或抢夺焦点。

#### Scenario: Keyboard submission and result

- **WHEN** 用户仅通过键盘填写字段并按 Enter 提交
- **THEN** 字段顺序与视觉顺序一致，加载和最终结果可被辅助技术感知，完成后不主动移动用户焦点
