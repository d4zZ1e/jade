# Spec Delta

## MODIFIED Requirements

### Requirement: Shared navigation shell

平台管理页面、租户工作空间概览及 404 SHALL 使用一致的品牌区、品牌标题下方的 Workspace 选择器、按工作空间范围过滤的主导航和主内容区，支持桌面侧栏及移动抽屉；所有工作空间页面 MUST 复用同一外壳。登录页与 `/workspaces` MUST 共用独立固定浅色的认证双栏卡片外壳，不显示工作台侧栏、顶部栏或主导航；登录完成后 `/workspaces` SHALL 保持左栏品牌简介，并将右栏登录表单替换为工作空间选择内容。全局设置抽屉 SHALL 继续供工作空间页面配置主题及框架外观。

#### Scenario: Switch destination

- **WHEN** 平台工作空间用户打开桌面侧栏或移动导航
- **THEN** 显示租户管理、用户管理与角色管理业务入口，键盘和折叠状态下仍可识别其名称

#### Scenario: Tenant navigation destination

- **WHEN** 租户工作空间用户打开桌面侧栏或移动导航
- **THEN** 只显示工作空间概览入口，不显示租户管理、用户管理或角色管理入口

#### Scenario: Standalone login layout

- **WHEN** 用户访问登录页面或工作空间选择页
- **THEN** 显示共用认证卡片而不显示工作台侧栏、顶部栏或主导航

#### Scenario: Workspace selection shares the login card

- **GIVEN** 用户已在 `/login` 完成登录且存在多个工作空间
- **WHEN** 应用进入 `/workspaces`
- **THEN** 继续显示同一蓝白双栏卡片与左侧品牌简介，右栏登录表单被工作空间选择内容直接替换，且仍不显示工作台外壳

### Requirement: Workspace content scrolling

工作台正文区 MUST 使用 Naive UI `NScrollbar` 独立纵向滚动，并使用当前主题主色系滑块；顶栏可见时 MUST 保持固定，不随正文滚动移出视口。正文、顶栏与底栏 MUST 左对齐并与侧栏保持紧凑间距，不得因宽屏内容居中产生过大的侧栏间隙。设置抽屉 SHALL 允许隐藏顶栏／底栏、调整底栏高度与版权文案，并可把底栏固定在正文滚动区之外。主动导航后正文滚动区 MUST 回到顶部，浏览器前进后退 MUST 恢复对应历史记录的正文滚动位置，主内容聚焦不得覆盖该位置。登录页与工作空间选择页仍使用自身页面滚动，不套用工作台滚动外壳。

#### Scenario: Scroll long workspace content

- **WHEN** 用户在租户管理页纵向滚动正文
- **THEN** 顶部栏和侧栏保持原位，正文区显示主题统一的 Naive UI 滚动条

#### Scenario: Navigate and return with content scroll

- **GIVEN** 用户在租户管理页将正文滚动到非顶部位置
- **WHEN** 用户导航到另一工作台页面再使用浏览器后退返回
- **THEN** 新页面正文从顶部开始，返回租户管理页后恢复此前正文滚动位置

#### Scenario: Authentication pages use page scrolling

- **WHEN** 用户在 812×375 横屏或 200% 缩放下查看登录页或工作空间选择页
- **THEN** 页面按自身内容自然纵向滚动，不显示工作台顶栏或正文滚动区，整页不横向溢出
