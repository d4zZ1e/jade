# login-experience Specification

## Purpose

为用户提供清晰、专注且可操作的统一登录入口，以蓝白双栏卡片展示产品简介和账号表单，并在提交过程中同步反馈忙碌状态、锁定输入、防止重复处理；登录后依据 IAM 认证上下文展示平台管理员标识与可切换租户，同时维护标签页会话与租户切换状态。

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

### Requirement: Unified account form

表单 SHALL 只提供用户名、密码两个输入字段与一个登录按钮，均有可见中文标签和必填提示。用户名去除首尾空白后 MUST 非空；密码 MUST 非空并按输入原样保留。应用 MUST 默认遮挡密码，支持粘贴与密码管理器，不能因前端展示而写入持久化存储或日志。密码输入框右侧 MUST 提供显隐切换按钮，支持指针与键盘操作并随当前状态提供中文可访问名称；切换 MUST 保留已输入值且不得触发表单提交，登录处理中 MUST 与输入框同步禁用。校验信息 MUST 仅显示在对应输入框下方，不得在表单顶部或结果区重复显示。输入框 MUST 保持 48px 高度与 16px 字号，输入文字、占位提示与左侧图标 MUST 垂直居中对齐于同一中线。

#### Scenario: Required fields are missing

- **WHEN** 用户提交空表单或仅含空白的用户名
- **THEN** 不发送登录请求，各字段的中文错误仅显示在对应输入框下方，不渲染表单顶部摘要；解除禁用后聚焦首个无效字段，单错聚焦对应字段，已填输入保留

#### Scenario: Field loses focus with an error

- **WHEN** 用户使必填字段失焦且校验未通过
- **THEN** 错误文案只显示在该输入框下方，不重复出现在结果区；辅助技术可通过隐藏播报获知错误

#### Scenario: Input content aligns with prefix icon

- **WHEN** 用户查看占位提示或在登录输入框中输入内容
- **THEN** 输入文字、占位提示与左侧图标保持同一垂直中线，控件高度为 48px、文字字号为 16px，不出现偏上或偏下

#### Scenario: Password remains unchanged

- **GIVEN** 用户输入非空密码且包含首尾空格
- **WHEN** 用户提交合法表单
- **THEN** 用户名按去除首尾空白后的值处理，密码按原始内容处理，不自动去除空格

#### Scenario: Toggle password visibility

- **GIVEN** 密码输入框已有输入
- **WHEN** 用户点击或使用键盘激活密码输入框右侧的显隐切换按钮
- **THEN** 密码在遮挡与明文之间切换，输入值保持不变，按钮图标与中文可访问名称同步更新，再次切换恢复遮挡

#### Scenario: Toggle keeps input and does not submit

- **GIVEN** 用户仅操作密码显隐切换按钮
- **WHEN** 用户在显示与隐藏状态之间切换
- **THEN** 不触发表单校验、提交或结果播报，不改变密码原值及其当前密码自动填充语义

#### Scenario: Toggle disables during busy state

- **GIVEN** 登录校验或登录请求正在进行
- **WHEN** 用户尝试操作密码显隐切换按钮
- **THEN** 切换按钮与密码输入框同步禁用，处理完成或失败后恢复可用

#### Scenario: Unified login

- **WHEN** 用户填写用户名和密码后提交
- **THEN** 登录请求只含 username 和密码，不包含 tenant_id，不自动选择租户；密码不去除首尾空白

### Requirement: Atomic busy state and duplicate submission prevention

用户点击登录或按 Enter 提交时，表单 MUST 立即显示按钮 loading 和“登录中”反馈，同时禁用用户名、密码和登录按钮。校验等待与异步处理期间的所有重复提交 MUST 被忽略；仅在本次处理结束后恢复操作，不能出现可再次提交但前次处理尚未结束的状态。

#### Scenario: Submit valid credentials

- **GIVEN** 用户名和密码已填写
- **WHEN** 用户点击登录
- **THEN** 按钮显示 loading，两个字段和按钮同时禁用，页面可感知地播报登录中状态，处理完成后统一恢复

#### Scenario: Repeated click and Enter

- **GIVEN** 一次提交正在校验或处理
- **WHEN** 用户重复点击登录、按 Enter 或再次触发表单提交
- **THEN** 不启动第二次校验或登录请求，已有 loading 与禁用状态保持一致

#### Scenario: Validation fails

- **WHEN** 本次提交未通过必填校验
- **THEN** loading 结束、所有字段及按钮恢复可用，焦点移至首个无效字段，所有错误只在对应输入框下方显示，用户可以修正并重新提交

### Requirement: Accessible login feedback

登录页 MUST 提供语义化主内容、跳转链接、可见焦点及关联字段的错误描述。正文对比度 MUST 至少 4.5:1，有意义的控件边界及焦点至少 3:1，主要操作至少 44×44 CSS px。忙碌与完成结果 MUST 有可感知的文字反馈，播报不得被忙碌容器延迟隐藏或抢夺焦点。

#### Scenario: Keyboard submission and result

- **WHEN** 用户仅通过键盘填写字段并按 Enter 提交
- **THEN** 字段顺序与视觉顺序一致，加载和最终结果可被辅助技术感知，失败反馈不抢夺焦点；成功进入工作台后聚焦主内容

### Requirement: IAM login completion and recoverable failure

登录 SHALL 调用 IAM 登录 API。仅在成功信封、令牌响应与 `auth_context` 有效时 MUST 创建会话、清除密码并进入工作台。凭据错误、限流、服务故障、网络故障、超时或异常响应 MUST 提供中文重试指引并恢复表单、保留输入。离开登录页 MUST 取消未完成请求，迟到结果 MUST NOT 创建会话或触发跳转。

#### Scenario: Login succeeds

- **WHEN** IAM 返回有效登录成功响应
- **THEN** 密码清除，令牌、过期时间及认证上下文保存为标签页会话，工作台依据上下文展示平台管理员标识与可切换租户；用户返回安全的原页面，目标缺失或无效时进入 `/tenants`

#### Scenario: Login fails

- **WHEN** IAM 返回 401、429、服务故障，或请求网络故障、超过 15 秒或响应不符合契约
- **THEN** 页面显示对应中文指引，不创建会话，恢复操作并保留输入供重试

#### Scenario: Leave while pending

- **WHEN** 用户在请求结束前离开登录页
- **THEN** 请求被取消，迟到成功不写入会话，重新进入时不保留密码

### Requirement: Authenticated context and tenant switching

工作台 MUST 只信任经过结构校验的 `auth_context` 识别当前用户、平台管理员标识、当前租户和全部可切换租户；租户 ID 为唯一字符串列表，当前租户必须为空或属于该列表。存在会话且用户有可切换租户时，顶栏 MUST 提供租户选择控件；`is_platform_admin` 为真时 MUST 显示“平台管理员”标识。切换租户 MUST 调用 `POST /api/v1/auth/switch-tenant` 并只提交目标字符串 `tenant_id`；成功后 MUST 以返回的新 Token 对、到期时间和最新上下文原子替换会话，失败 MUST 保留原有会话并给出中文提示。切换期间 MUST 防止重复操作，退出、新登录或切换完成后迟到的旧刷新或切换结果 MUST NOT 覆盖当前会话。

#### Scenario: Recognize login context

- **WHEN** 登录成功响应包含平台管理员标识与多个可切换租户
- **THEN** 工作台显示“平台管理员”标识与租户选择控件，选择项使用响应中的全部租户，未选择租户时显示“选择租户”

#### Scenario: Switch tenant successfully

- **WHEN** 用户选择目标租户且切换接口返回有效的新 Token 对与上下文
- **THEN** 请求只含字符串 `tenant_id`，会话原子更新为新 Access Token、Refresh Token、到期时间与上下文，顶栏显示目标租户，旧刷新结果不能覆盖新状态

#### Scenario: Switch tenant is rejected

- **WHEN** 切换接口返回 403、其他错误或无效响应
- **THEN** 原会话、令牌与当前租户保持不变，控件恢复可用并显示中文失败提示

#### Scenario: Context has no switchable tenant or platform role

- **WHEN** `tenants` 为空或 `is_platform_admin` 为假
- **THEN** 分别隐藏租户选择控件或平台管理员标识，不从用户名、Token 内容或当前页面推断缺失资格

### Requirement: Tab session lifecycle

登录会话 SHALL 仅保留在当前标签页，刷新页面可恢复；令牌、过期时间与认证上下文 MUST 一起保存。密码 MUST NOT 写入会话或日志。用户 SHALL 能通过工作台账户菜单使用鼠标或键盘退出，清除本地会话并回到登录页。损坏存储 MUST 回退为未登录，存储受限 MUST 不阻止当前内存会话使用。

#### Scenario: Reload and local logout

- **GIVEN** 用户已登录
- **WHEN** 用户刷新页面后通过账户菜单退出
- **THEN** 刷新时会话仍可用，退出后会话被清除并进入无密码的登录页

### Requirement: On demand access token refresh

访问令牌获取能力 SHALL 在距到期不足 30 秒时按需刷新，并合并并发刷新。刷新 MUST 仅提交 refresh_token，保持原 Refresh Token、其过期时间与认证上下文；任何刷新失败或 Refresh Token 到期 MUST 清除会话；发生于业务请求恢复流程时 MUST 跳转登录页。退出、新登录或租户切换后的旧刷新 MUST NOT 覆盖当前状态。

#### Scenario: Concurrent refresh

- **WHEN** 多个调用同时请求即将到期的 Access Token
- **THEN** 仅发送一次刷新请求，调用获得同一新 Access Token，Refresh Token 不轮换

#### Scenario: Logout during refresh

- **WHEN** 刷新尚未完成时用户退出
- **THEN** 晚返回的刷新结果不恢复会话

### Requirement: Automatic authenticated HTTP recovery

HTTP 请求 SHALL 自动携带当前 Access Token。业务 401 MUST 刷新令牌并以新令牌重试原请求，最多一次；并发刷新 MUST 合并，登录和刷新接口 MUST 排除自动鉴权及重试。刷新失败或重试后仍 401 MUST 清除当前会话并跳转登录页。第三方 origin MUST NOT 自动接收本应用令牌。取消、退出或切换账号后的旧请求 MUST NOT 重放或破坏新会话。

#### Scenario: Recover a business request

- **WHEN** 业务请求携带的 Access Token 被服务端以 401 拒绝
- **THEN** 发送一次刷新请求并用新 Access Token 重试原方法、URL、参数、请求体与业务 Header，成功后向调用方返回业务结果

#### Scenario: Concurrent and delayed unauthorized responses

- **WHEN** 同一会话多个请求返回 401，其中旧令牌的部分响应迟于刷新完成
- **THEN** 并发请求共用一次刷新，迟到响应复用新令牌，每个业务请求最多重试一次

#### Scenario: Refresh or retry fails

- **WHEN** 刷新返回错误或异常响应、网络故障、超时，或业务重试仍返回 401
- **THEN** 清除当前会话、终止恢复并跳转登录页，并发失败不重复清理或跳转

#### Scenario: Excluded authentication endpoints

- **WHEN** 登录或刷新接口返回 401
- **THEN** 接口自身不触发再次刷新或自动重试，避免递归；登录错误仍显示在登录页供修正

#### Scenario: Session changes or request is canceled

- **WHEN** 恢复期间请求被取消，或用户退出／切换账号
- **THEN** 旧请求不再重试，旧结果不恢复已退出会话或清除新会话
