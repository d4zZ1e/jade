pub(crate) mod repository;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnershipRule {
    TenantWide,
    OwnerOnly,
}

pub(crate) const RBAC_WITH_DOMAINS_MODEL: &str = r#"
[request_definition]
r = sub, dom, obj, act

[policy_definition]
p = sub, dom, obj, act

[role_definition]
g = _, _, _

[policy_effect]
e = some(where (p.eft == allow))

[matchers]
m = g(r.sub, p.sub, r.dom) && r.dom == p.dom && r.obj == p.obj && r.act == p.act
"#;
