# Spec Delta

## MODIFIED Requirements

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
