# Spec Delta

## MODIFIED Requirements

### Requirement: Create role

用户 SHALL 通过必填编码、必填名称、可选描述与至少一个平台权限创建默认启用的普通平台角色。编码去除首尾空白并转 ASCII 小写后 MUST 为 3–64 位小写字母、数字、点、下划线或连字符且以字母或数字开头；名称去除首尾空白后 MUST 为 1–128 个 Unicode 字符；描述提供值时去除首尾空白且 MUST 最多 512 个 Unicode 字符。提交期间 MUST 防止重复操作。

#### Scenario: Successful creation

- **WHEN** 用户提交有效编码、名称、可选描述与至少一个权限且服务端创建并完成权限绑定
- **THEN** 弹窗关闭，播报已绑定权限数量并重新查询第一页

#### Scenario: Invalid fields or conflicts

- **WHEN** 字段不合法、未选择权限或服务端返回 `ROLE.CODE_CONFLICT`
- **THEN** 在对应字段显示中文错误、聚焦该字段并保留输入，用户可修改后重试

### Requirement: Edit role profile

用户 SHALL 编辑普通角色的名称与描述，角色编码、ID 与系统角色 MUST 不可修改。页面 MUST 读取最新详情后开放编辑；描述留空 MUST 提交 `null` 清除，更新 MUST 提交详情读取到的 `version`，失败时保留输入并提供恢复路径。

#### Scenario: Edit profile

- **WHEN** 用户打开编辑并提交有效名称与描述
- **THEN** 资料更新请求仅提交名称、描述（或清空值）与 `version`，成功后刷新当前列表

#### Scenario: Detail unavailable or update failed

- **WHEN** 编辑详情查询失败或资料更新失败
- **THEN** 显示对应错误与重试入口，未加载详情时不得提交，失败输入不被清空

## ADDED Requirements

### Requirement: Permission tree and binding on creation

创建弹窗打开时 MUST 以资源树加载当前账号可访问的 active 平台权限目录，支持按资源整组级联勾选并展示已选数量；目录加载中、失败或为空时 MUST NOT 提交创建并提供中文状态与重试入口。创建角色请求 MUST 只提交角色资料；创建成功后 SHALL 一次提交包含全部所选权限码的 `permission_codes` 列表，由服务端整批原子校验并绑定。权限绑定失败时 MUST 保留弹窗与待绑定权限、锁定已创建角色资料、避免重复创建角色，并在重试时整批重新提交相同权限列表（服务端幂等）。

#### Scenario: Permission catalog available

- **WHEN** 用户打开创建弹窗且权限目录加载成功
- **THEN** 以按资源分组的树视图展示可分配权限，整组勾选可级联选择子权限

#### Scenario: Permission catalog loading or unavailable

- **WHEN** 权限目录仍在加载、加载失败或为空
- **THEN** 显示中文加载、错误或空状态并禁用创建；失败或为空时提供重新加载权限入口

#### Scenario: No permission selected

- **WHEN** 用户未选择任何权限就提交创建
- **THEN** 在权限区域显示中文错误并聚焦该区域，保留已填资料且不发送创建请求

#### Scenario: Permission binding fails

- **WHEN** 角色创建成功但批量权限授予以权限或服务错误失败
- **THEN** 服务端整批不生效，弹窗保留并提示权限绑定未完成，用户可整批重试相同权限列表且服务端不会重复创建同一角色；关闭弹窗时刷新列表并提示权限绑定尚未完成

### Requirement: Permission tree and diff sync on edit

编辑弹窗打开时 MUST 并行加载最新角色详情、当前账号可访问的 active 平台权限目录与角色当前已绑定权限，并以资源树回填已绑定勾选。权限目录或已绑定权限加载中、加载失败或目录为空时 MUST 禁止保存并提供中文状态与重试入口。编辑保存 SHALL 先提交携带读取版本的角色资料更新，再计算差异：新增权限以 `permission_codes` 列表一次批量授予，移除权限按已绑定 `Permission.id` 逐个撤销，允许清空全部权限。权限同步任一步失败时 MUST 保留弹窗、锁定表单与权限树、提示剩余待同步项数并提供“重试同步权限”；重试 MUST 只继续剩余未成功的授予或撤销步骤，不重复更新资料或已成功步骤。进入权限同步阶段的错误 MUST NOT 被误判为角色资料版本冲突。关闭未完成同步的弹窗时 SHALL 清空待同步状态、刷新列表并提示角色信息已更新但权限同步尚未完成。

#### Scenario: Edit loads bound permissions

- **WHEN** 用户打开编辑弹窗且详情、权限目录与已绑定权限加载成功
- **THEN** 权限树回填当前已绑定权限的勾选并展示已选数量，加载完成前禁用保存

#### Scenario: Save permission diff

- **WHEN** 用户修改权限勾选并保存
- **THEN** 先更新角色资料，再只批量授予新增权限并只逐个撤销移除权限，成功后刷新列表并播报权限已同步

#### Scenario: Partial permission sync failure

- **WHEN** 编辑资料更新成功但后续权限授予或撤销部分失败
- **THEN** 保留弹窗与待同步项、锁定表单与权限树并显示剩余项数；重试只继续剩余步骤，不重复更新资料或已成功项

#### Scenario: Close editor during incomplete sync

- **WHEN** 用户在权限同步未完成时关闭编辑弹窗
- **THEN** 清空待同步状态、刷新列表并提示角色信息已更新但权限同步尚未完成
