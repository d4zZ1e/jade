# Spec Delta

## MODIFIED Requirements

### Requirement: Shared navigation shell

平台管理页面、租户总览、成员管理、租户角色管理及 404 SHALL 使用一致的品牌区、品牌标题下方的 Workspace 选择器、按工作空间范围过滤的主导航和主内容区，支持桌面侧栏及移动抽屉；所有工作空间页面 MUST 复用同一外壳。登录页与 `/workspaces` MUST 共用独立认证双栏卡片外壳并沿用当前主题、配色与圆角，不显示工作台侧栏、顶部栏或主导航；登录完成后 `/workspaces` SHALL 保持左栏品牌简介，并将右栏登录表单替换为工作空间选择内容。全局设置抽屉 SHALL 继续供工作空间页面配置主题及框架外观。

#### Scenario: Switch destination

- **WHEN** 平台工作空间用户打开桌面侧栏或移动导航
- **THEN** 显示租户管理、用户管理与角色管理业务入口，键盘和折叠状态下仍可识别其名称

#### Scenario: Tenant navigation destination

- **WHEN** 租户工作空间用户打开桌面侧栏或移动导航
- **THEN** 存在 `iam:overview:read` 时显示租户总览入口；存在成员读取权限时显示成员管理入口，存在 `iam:role:read` 时显示租户角色管理入口；不显示租户管理、用户管理或平台 `/roles` 入口

#### Scenario: Standalone login layout

- **WHEN** 用户访问登录页面或工作空间选择页
- **THEN** 显示共用认证卡片而不显示工作台侧栏、顶部栏或主导航

#### Scenario: Workspace selection shares the login card

- **GIVEN** 用户已在 `/login` 完成登录且存在多个工作空间
- **WHEN** 应用进入 `/workspaces`
- **THEN** 继续显示同一双栏卡片与左侧品牌简介，沿用当前主题、配色与圆角，右栏登录表单被工作空间选择内容直接替换，且仍不显示工作台外壳

### Requirement: Workspace header structure

工作台 Header SHALL 自左向右展示当前位置面包屑、预留搜索输入框、设置、语言切换与头像入口。面包屑 MUST 标明“工作空间”与当前页面，并 SHALL 支持在设置抽屉中隐藏或显示图标；搜索框 MUST 提供可访问名称与占位提示，并 MUST 与其他输入控件共用 `--radius-control` 圆角 token，不得单独放大圆角；右侧入口 MUST 按设置、语言切换、头像顺序排列，并具有可识别名称。设置入口 MUST 打开设置抽屉；头像入口 SHALL 打开账户菜单并可通过“退出登录”清除会话；搜索与语言切换当前 SHALL 只呈现页面效果，不触发搜索或语言切换业务行为。

#### Scenario: Desktop header arrangement

- **GIVEN** 用户在桌面视口打开租户管理页
- **THEN** Header 左侧显示“工作空间 / 租户管理”面包屑，中间显示预留搜索输入框，右侧按设置、语言切换、头像顺序排列

#### Scenario: Header placeholders keep page state

- **GIVEN** 用户位于租户管理页
- **WHEN** 用户聚焦或输入预留搜索框，或点击语言切换
- **THEN** 页面地址、当前页面内容与导航状态保持不变，占位入口不触发业务功能

#### Scenario: Settings opens the settings drawer

- **WHEN** 用户在工作台点击“设置”
- **THEN** 打开右侧设置抽屉，页面地址与当前页面内容保持不变，关闭后焦点返回设置入口

#### Scenario: Header search exposes accessible ripple feedback

- **GIVEN** 用户位于工作台页面
- **WHEN** 用户聚焦预留搜索输入框
- **THEN** 输入框显示全局 2px 语义色焦点边框与波纹反馈，并提供可访问名称

### Requirement: Compact information workspace

工作台 Content SHALL 聚焦筛选和信息展示，不显示独立大标题、眉题或介绍区。所有工作空间内容页 MUST 强制占满可用 Content 宽度，不得回退为 `1200px` 居中窄栏；铺满规则 MUST 由工作空间路由统一派生，新增工作空间内容页自动继承，不依赖逐页可选开关。信息管理页的筛选与列表 MUST 保持两个独立卡片并铺满可用宽度；创建和刷新置于列表工具栏，分页紧邻数据。框架 SHALL 使用紧凑默认尺寸，保留既有自定义设置和必要的页面位置语义。登录页与 `/workspaces` 使用独立双栏卡片布局；`/forbidden` 与 404 等基础说明页可保留最大 `1200px` 宽度。

#### Scenario: Open tenant management

- **WHEN** 用户进入租户管理
- **THEN** 内容从行内筛选开始，下面显示列表和操作，无独立可见页头；页面名称仍可由面包屑和辅助技术识别

#### Scenario: Dense result display

- **WHEN** 用户查看少量或较多租户记录
- **THEN** 分页紧跟表格，长表自然滚动，窄屏仅在具名表格区域内横向滚动

#### Scenario: Workspace content fills available width

- **WHEN** 用户在宽屏打开任一工作空间内容页，包括后续通过工作空间清单新增的页面
- **THEN** 主内容占满可用 Content 宽度且左对齐，不受 `1200px` 最大宽度限制，不出现居中留白
