# Spec Delta

## MODIFIED Requirements

### Requirement: Member status transitions and explicit restore

页面 MUST 仅展示与当前状态匹配的状态操作：已启用成员可“停用”或“移除”，已停用成员可“启用”或“移除”，已移除成员只可“恢复”。启用、停用与移除 MUST 先显示目标成员和动作影响确认，确认后分别提交 `active`、`disabled`、`removed`；恢复 MUST 调用显式恢复接口并回到启用状态，沿用原成员 ID 与创建时间。取消 MUST 不发送请求；页面 MUST NOT 提供成员硬删除入口。操作成功后 SHALL 刷新当前筛选，若页码越界则回退至有效页。成员行“编辑”入口、成员信息与所属角色编辑由 `member-role-management` 能力管理，不属于成员状态操作；停用或已移除成员仍可查看与取消既有角色。

#### Scenario: Disable and enable

- **WHEN** 用户在确认弹窗确认停用或启用成员
- **THEN** 仅提交目标状态，成功后刷新列表并显示新的状态与对应操作

#### Scenario: Remove and restore

- **WHEN** 用户确认移除已启用或已停用成员，随后在已移除筛选中确认恢复
- **THEN** 移除只提交 `removed` 状态，恢复调用恢复接口且不创建新成员记录

#### Scenario: Cancel or conflicting transition

- **WHEN** 用户取消确认，或服务端因当前状态不允许而返回 `MEMBER.INVALID_TRANSITION`
- **THEN** 取消不改变服务端数据；冲突时保留弹窗、显示中文说明，刷新后可重新确认
