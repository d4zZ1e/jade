# login-experience Specification

## Purpose

为用户提供清晰、专注且可操作的统一登录入口，以双栏卡片展示产品简介和账号表单，并在提交过程中同步反馈忙碌状态、锁定输入、防止重复处理；登录后依据 IAM Workspace 模型识别全部平台／租户工作空间与平台管理员身份，在多个工作空间时让用户明确选择，在工作台侧栏提供持续可用的 Workspace 切换入口，同时维护标签页会话、令牌与工作空间选择状态。

## Requirements

### Requirement: Centered split login card

登录页与工作空间选择页 SHALL 共用同一双栏卡片外壳，并沿用设置抽屉中的主题模式、主题配色与圆角，与工作台外观保持一致；在空间充足时将卡片水平与垂直居中。桌面卡片 MUST 分左右两栏，左侧为品牌简介与非交互设计点缀，右侧展示登录表单或在登录完成后直接呈现工作空间选择内容；小屏 MUST 按简介、右栏内容顺序堆叠。内容超出视口时 MUST 可自然纵向滚动且无整页横向溢出。

#### Scenario: Desktop split layout

- **WHEN** 用户在 1440 CSS px 宽视口打开登录页
- **THEN** 卡片居中显示，简介位于左侧、表单位于右侧，字段和主操作完整可见

#### Scenario: Small screen and landscape reflow

- **WHEN** 用户在 375 CSS px 宽视口、812×375 横屏或 200% 缩放下查看登录页或工作空间选择页
- **THEN** 简介和右栏内容按可用空间重排，主要操作可通过自然纵向滚动到达，页面不横向溢出

#### Scenario: Workspace selection shares the split card

- **GIVEN** 用户在 1440 CSS px 宽视口完成登录并进入 `/workspaces`
- **THEN** 卡片保持居中与左右两栏，左侧品牌简介保持原位，右侧原登录表单直接替换为工作空间选择内容且不保留登录输入框

### Requirement: Static card presentation

登录页与工作空间选择页共用的认证卡片 MUST 不使用外框线，静止时以柔和阴影与页面背景区分。鼠标移入、移出或悬停卡片 MUST NOT 引起位移、阴影、边框或其他视觉变化。键盘焦点进入卡片时，卡片 SHALL 仅轻微增强阴影并将清晰反馈留给字段或控件自身，不改变右栏布局或移动焦点；减少动态效果启用时 MUST 取消非必要过渡与动画，保留静态阴影和字段焦点边框。

#### Scenario: Pointer enters and leaves

- **WHEN** 用户将鼠标移入卡片后再移出
- **THEN** 卡片不显示外描边，位置、阴影和外观全程保持不变，输入内容和页面滚动位置保持不变

#### Scenario: Keyboard and reduced motion

- **GIVEN** 用户启用减少动态效果
- **WHEN** 用户用键盘聚焦卡片内字段
- **THEN** 字段焦点边框与卡片静态阴影仍清晰可见，卡片不发生位移或过渡，输入框不播放扩散动画

#### Scenario: Workspace selection card stays static

- **WHEN** 用户将鼠标移入或移出工作空间选择页的卡片
- **THEN** 卡片不显示外描边，位置、阴影和外观保持不变，工作空间选项与页面滚动位置不发生变化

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
- **THEN** 登录请求只含 username 和密码，不包含 tenant_id；密码不去除首尾空白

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

登录 SHALL 调用 IAM 登录 API。仅在成功信封、令牌响应与 Workspace 模型（`user`、`workspaces`、`defaultWorkspaceId`）有效时 MUST 创建会话并清除密码。凭据错误、限流、服务故障、网络故障、超时或异常响应 MUST 提供中文重试指引并恢复表单、保留输入。离开登录页 MUST 取消未完成请求，迟到结果 MUST NOT 创建会话或触发跳转。

#### Scenario: Login succeeds

- **WHEN** IAM 返回包含有效令牌与多个工作空间的有效登录成功响应
- **THEN** 密码清除，令牌、过期时间、用户、全部工作空间与默认工作空间保存为标签页会话，页面进入 `/workspaces` 供用户选择，并保留安全的原始返回目标

#### Scenario: Single workspace enters directly

- **GIVEN** 登录响应恰好包含一个工作空间
- **WHEN** 唯一工作空间为 `PLATFORM`
- **THEN** 直接选中该工作空间并进入平台默认首页，不发送租户切换请求

#### Scenario: Single tenant workspace switches before entering

- **GIVEN** 登录响应恰好包含一个 `TENANT` 工作空间
- **WHEN** 用户提交有效凭据
- **THEN** 登录流程自动以该租户 ID 调用 `POST /api/v1/auth/switch-tenant`，成功后用返回的新令牌与最新 Workspace 模型创建已选择的会话并直接进入租户工作空间首页；切换失败或响应缺少目标工作空间时清除会话并显示中文错误

#### Scenario: Login fails

- **WHEN** IAM 返回 401、429、服务故障，或请求网络故障、超过 15 秒或响应不符合契约
- **THEN** 页面显示对应中文指引，不创建会话，恢复操作并保留输入供重试

#### Scenario: Leave while pending

- **WHEN** 用户在请求结束前离开登录页
- **THEN** 请求被取消，迟到成功不写入会话，重新进入时不保留密码

### Requirement: Workspace context validation

工作台 MUST 只信任经过结构校验的 `user`、`workspaces` 与 `defaultWorkspaceId` 识别当前用户、全部可见工作空间与平台管理员身份。`user.id` MUST 为合法 Snowflake 字符串且名称非空；工作空间 `id` MUST 唯一；`PLATFORM` 工作空间的 `id` MUST 为 `platform` 且不得携带 `tenantId`；`TENANT` 工作空间的 `id` MUST 为 `tenant:<tenantId>` 且 `tenantId` 为合法 Snowflake；`defaultWorkspaceId` MUST 为 `null` 或属于工作空间列表。平台管理员身份 MUST 由存在 `PLATFORM` 工作空间推导，租户工作空间列表 MUST 由 `scope = "TENANT"` 的项提供；前端 MUST NOT 从用户名、Token 内容或当前页面推断资格或可见工作空间。

#### Scenario: Recognize workspace model

- **WHEN** 登录成功响应包含平台工作空间与多个租户工作空间
- **THEN** 会话识别当前用户、默认工作空间建议、平台管理员身份与全部租户工作空间，界面按响应顺序展示全部可选工作空间

#### Scenario: Reject invalid workspace model

- **WHEN** 登录、切换或刷新响应缺少有效用户、包含重复或非法工作空间、`PLATFORM` 带 `tenantId`、`TENANT` 的 `id` 与 `tenantId` 不一致，或 `defaultWorkspaceId` 不在列表中
- **THEN** 响应按异常处理，不建立或覆盖有效会话，并显示中文错误或恢复未登录状态

### Requirement: Workspace selection page

存在多个工作空间且尚未选择时，应用 MUST 进入独立于工作台的 `/workspaces` 页面，由用户明确选择进入哪个工作空间；`defaultWorkspaceId` MUST 仅作为默认建议保留，不得跳过用户选择。选择页 MUST 复用登录页双栏卡片外壳并沿用当前主题、配色与圆角，登录完成后左栏品牌简介保持原位，右栏登录表单 MUST 直接替换为选择内容；选择页 SHALL 展示当前用户名称、全部平台与租户工作空间及范围说明，支持进入中状态、重复操作防护、中文失败提示、无工作空间空状态与退出登录。选择成功后 MUST 进入所选工作空间首页，并恢复属于该工作空间范围的安全返回目标。

#### Scenario: Multiple workspaces require explicit choice

- **GIVEN** 用户已登录且响应包含多个工作空间，`defaultWorkspaceId` 也指向其中一项
- **WHEN** 用户访问受保护页面或登录后尚未选择
- **THEN** 应用进入 `/workspaces?redirect=<原目标>`，展示全部工作空间而不自动选中默认项，用户选择前不进入任何工作空间

#### Scenario: Choose platform workspace

- **WHEN** 用户在 `/workspaces` 选择 `PLATFORM` 工作空间
- **THEN** 只更新本地选择并进入平台工作空间首页，不调用 `switch-tenant`；属于平台范围的返回目标被恢复，租户范围目标回退到平台首页

#### Scenario: Choose tenant workspace

- **WHEN** 用户在 `/workspaces` 选择 `TENANT` 工作空间
- **THEN** 调用 `POST /api/v1/auth/switch-tenant` 且请求只含目标字符串 `tenant_id`，成功后原子更新令牌与 Workspace 模型并进入租户工作空间首页；属于租户范围的返回目标被恢复，平台范围目标回退到租户首页

#### Scenario: Workspace selection is rejected

- **WHEN** 切换接口返回 403、其他错误、无效响应或响应缺少目标工作空间
- **THEN** 原会话、令牌与当前选择保持不变，选择页或选择器恢复可用并显示中文失败提示

#### Scenario: No accessible workspace

- **WHEN** 登录响应或会话中的 `workspaces` 为空
- **THEN** 用户停留在 `/workspaces` 空状态说明，不进入工作台外壳，并可通过“退出登录”清除会话返回登录页

#### Scenario: Workspace selection replaces login form

- **GIVEN** 用户已登录且存在多个工作空间
- **WHEN** 应用从 `/login` 进入 `/workspaces`
- **THEN** 页面仍显示登录双栏卡片和左侧品牌简介，右栏不再渲染用户名、密码或登录按钮，而是直接显示工作空间选择内容，且不出现工作台外壳

### Requirement: Sidebar workspace switching and scoped navigation

工作台 MUST 在桌面侧栏品牌标题下方与移动导航抽屉标题下方提供 Workspace 选择器。存在多个工作空间时 SHALL 使用下拉菜单展示全部工作空间、当前项与平台／租户范围，切换中 MUST 禁用重复操作并显示“切换中…”，失败 MUST 保留当前选择并显示中文提示；仅有一个工作空间时 SHALL 静态展示当前项。侧栏折叠后 MUST 保留可访问名称与悬停提示，开启折叠菜单名时 SHALL 显示可见名称。切换到 `PLATFORM` MUST 只更新本地选择；切换到 `TENANT` MUST 调用 `switch-tenant` 并以新 Token 对、到期时间与最新 Workspace 模型原子替换会话，成功后进入目标工作空间首页。主导航 MUST 按当前工作空间的 `scope` 过滤，平台与租户工作空间显示不同菜单。切换期间及退出、新登录、切换完成后迟到的旧刷新或切换结果 MUST NOT 覆盖当前会话。

#### Scenario: Sidebar switcher location and collapsed access

- **WHEN** 用户查看桌面侧栏或打开移动导航抽屉
- **THEN** Workspace 选择器位于品牌标题下方、主导航上方；多个工作空间时可展开全部响应项，侧栏折叠后仍可通过图标、中文可访问名称或 tooltip 识别并操作

#### Scenario: Switch directly from workspace

- **GIVEN** 用户已在平台或租户工作空间
- **WHEN** 用户通过侧栏选择器选择另一个工作空间
- **THEN** 平台项直接本地选中，租户项调用 `switch-tenant` 成功后才原子替换令牌与模型，随后进入所选工作空间首页；失败时保留原会话与当前选择

#### Scenario: Scoped navigation menus

- **WHEN** 当前工作空间为 `PLATFORM`
- **THEN** 主导航展示租户管理、用户管理与角色管理，不展示租户总览

#### Scenario: Tenant navigation and scope guard

- **WHEN** 当前工作空间为 `TENANT`
- **THEN** 主导航展示租户工作空间内当前权限可访问的入口；直接访问平台页面时守卫回到租户首个可访问页面，不从用户名或标识推断平台权限

### Requirement: Tab session lifecycle

登录会话 SHALL 仅保留在当前标签页，刷新页面可恢复；令牌、过期时间、用户、全部工作空间、`defaultWorkspaceId` 与本地 `selectedWorkspaceId` MUST 一起保存。密码 MUST NOT 写入会话或日志。用户 SHALL 能通过工作台账户菜单使用鼠标或键盘退出，清除本地会话并回到登录页。旧版仅含 `auth_context` 或选中项不在工作空间列表中的存储、以及损坏存储 MUST 回退为未登录；存储受限 MUST NOT 阻止当前内存会话使用。

#### Scenario: Reload and local logout

- **GIVEN** 用户已登录
- **WHEN** 用户刷新页面后通过账户菜单退出
- **THEN** 刷新时会话恢复并保留当前工作空间选择，退出后会话被清除并进入无密码的登录页

#### Scenario: Discard legacy session

- **WHEN** 标签页存储中只有旧 `auth_context` 模型、损坏 JSON，或 `selectedWorkspaceId` 不属于 `workspaces`
- **THEN** 会话被清除，用户回到未登录状态，不尝试恢复旧认证模型

### Requirement: On demand access token refresh

访问令牌获取能力 SHALL 在距到期不足 30 秒时按需刷新，并合并并发刷新。刷新 MUST 仅提交 refresh_token，保持原 Refresh Token、其过期时间、Workspace 模型与当前工作空间选择；任何刷新失败或 Refresh Token 到期 MUST 清除会话；发生于业务请求恢复流程时 MUST 跳转登录页。退出、新登录或工作空间切换后的旧刷新 MUST NOT 覆盖当前状态。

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

### Requirement: Authentication and workspace operation notifications

登录、进入工作空间、切换工作空间及退出登录成功后 MUST 通过 Naive UI Message 提示；成功结果 MUST NOT 写入登录表单结果区或选择页容器内联文字。登录忙碌状态、字段校验及登录／进入／切换失败 SHALL 保留在结果区、字段下方或选择页容器中；请求被取消或离开页面后 MUST NOT 弹出迟到成功通知。

#### Scenario: Login and workspace actions use Message

- **WHEN** 用户登录成功、进入工作空间成功、切换工作空间成功或退出登录完成
- **THEN** 应用通过 Naive UI Message 显示对应中文成功提示，并按既有规则跳转与清除密码或会话

#### Scenario: Failures and cancellations keep context

- **WHEN** 登录字段校验失败、登录或切换请求失败，或离开页面导致请求被取消
- **THEN** 错误与忙碌反馈保留在原有结果区或字段下方，不显示成功通知
