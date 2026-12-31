# Spec Delta

## MODIFIED Requirements

### Requirement: Addressable application pages

应用 SHALL 提供 `/tenants` 租户管理、`/users` 用户管理、`/roles` 角色管理业务页面及 `/login` 登录页面，根地址 `/` MUST 重定向至租户管理。主导航 MUST 包含租户管理、用户管理与角色管理，不再包含开发起点、组件示例、偏好设置或登录入口；文档标题包含当前页面与应用标题。

#### Scenario: Direct visit to a known page

- **WHEN** 已登录用户访问 `/` 或刷新租户管理
- **THEN** 显示 `/tenants` 租户管理与对应标题

#### Scenario: Open user management

- **WHEN** 已登录用户从导航或直接地址打开 `/users`
- **THEN** 显示用户管理页面、当前导航与对应标题

#### Scenario: Open role management

- **WHEN** 已登录用户从导航或直接地址打开 `/roles`
- **THEN** 显示角色管理页面、当前导航与对应标题

#### Scenario: Guest access

- **WHEN** 未登录用户访问租户管理
- **THEN** 跳转登录，成功后返回原租户地址并保留查询与锚点

#### Scenario: Direct visit to login

- **WHEN** 未登录用户直接访问 `/login`
- **THEN** 显示独立登录页与登录标题；已有会话访问该地址时进入租户管理

#### Scenario: Navigate to login from workspace

- **WHEN** 用户在工作台通过账户菜单退出登录
- **THEN** 清除本地会话并进入 `/login`；主导航不再提供独立登录入口

### Requirement: Shared navigation shell

租户管理、用户管理、角色管理及 404 SHALL 使用一致的品牌区、租户与用户导航和主内容区，支持桌面侧栏及移动抽屉；角色管理 MUST 复用同一导航与外壳。登录页 MUST 使用独立布局。全局设置抽屉 SHALL 继续供管理页面配置主题及框架外观。

#### Scenario: Switch destination

- **WHEN** 用户打开桌面侧栏或移动导航
- **THEN** 显示租户管理、用户管理与角色管理业务入口，键盘和折叠状态下仍可识别其名称

#### Scenario: Standalone login layout

- **WHEN** 用户访问登录页面
- **THEN** 显示独立登录卡片而不显示工作台侧栏或导航
