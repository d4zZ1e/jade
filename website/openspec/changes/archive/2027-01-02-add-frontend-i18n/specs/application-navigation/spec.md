# Spec Delta

## MODIFIED Requirements

### Requirement: Workspace header structure

工作台 Header SHALL 自左向右展示当前位置面包屑、预留搜索输入框、设置、语言切换与头像入口。面包屑 MUST 标明“工作空间”与当前页面，并 SHALL 支持在设置抽屉中隐藏或显示图标；搜索框 MUST 提供可访问名称与占位提示，并 MUST 与其他输入控件共用 `--radius-control` 圆角 token，不得单独放大圆角；右侧入口 MUST 按设置、语言切换、头像顺序排列，并具有可识别名称。设置入口 MUST 打开设置抽屉；语言入口 MUST 打开仅含“简体中文”和“English”的菜单，并在选择后即时切换界面语言、保存偏好且保持当前页面；头像入口 SHALL 打开账户菜单并可通过“退出登录”清除会话；搜索当前 SHALL 只呈现页面效果，不触发搜索业务行为。

#### Scenario: Desktop header arrangement

- **GIVEN** 用户在桌面视口打开租户管理页
- **THEN** Header 左侧显示“工作空间 / 租户管理”面包屑，中间显示预留搜索输入框，右侧按设置、语言切换、头像顺序排列

#### Scenario: Header placeholders keep page state

- **GIVEN** 用户位于租户管理页
- **WHEN** 用户聚焦或输入预留搜索框，或打开语言菜单选择语言
- **THEN** 搜索不触发查询；语言菜单不改变页面地址与导航结构，只切换并保存语言偏好

#### Scenario: Settings opens the settings drawer

- **WHEN** 用户在工作台点击“设置”
- **THEN** 打开右侧设置抽屉，页面地址与当前页面内容保持不变，关闭后焦点返回设置入口

#### Scenario: Header search exposes accessible ripple feedback

- **GIVEN** 用户位于工作台页面
- **WHEN** 用户聚焦预留搜索输入框
- **THEN** 输入框显示全局 2px 语义色焦点边框与波纹反馈，并提供可访问名称

#### Scenario: Header language switch updates locale

- **GIVEN** 用户位于工作台页面且当前语言为简体中文
- **WHEN** 用户打开语言菜单并选择 English
- **THEN** 当前页面、导航与文档标题立即切换为英文，地址保持不变，刷新后仍保持英文
