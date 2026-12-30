mod common;

use iam_api::{
    AuditActor, MemberChanges, MemberFilter, MemberStatus, NewMember, NewTenant, NewUser,
    OwnershipRule, Services, TenantFilter, UserFilter, UserStatus,
};
use iam_database::PgPool;
use iam_http::{
    IdentityEvidence, Principal, PrincipalScope, RequestId, RoutePolicy, Security, SecurityBackend,
    SecurityError, SnowflakeId,
};
use iam_http::{PageRequest, Pagination};
use sqlx::{FromRow, Postgres, QueryBuilder};
use std::collections::HashSet;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FixtureError {
    NotFound,
    Invalid,
    Internal,
}

#[derive(Clone, Copy, Debug, Default)]
struct UntrustedFields {
    tenant_id: Option<SnowflakeId>,
    owner_id: Option<SnowflakeId>,
}

#[derive(Clone, Debug, FromRow, PartialEq, Eq)]
struct OwnerDocument {
    id: i64,
    tenant_id: i64,
    owner_id: i64,
    name: String,
    status: String,
}

#[derive(Clone)]
struct OwnerOnlyFixture {
    pool: PgPool,
    services: Arc<Services>,
}

struct FixtureBackend {
    user_id: SnowflakeId,
    tenant_id: Option<SnowflakeId>,
    member_id: SnowflakeId,
    platform: bool,
}

impl SecurityBackend for FixtureBackend {
    async fn authenticate(&self, bearer: Option<&str>) -> Result<IdentityEvidence, SecurityError> {
        if bearer != Some("fixture") {
            return Err(SecurityError::Unauthorized);
        }
        Ok(IdentityEvidence {
            user_id: self.user_id,
            tenant_id: self.tenant_id,
            internal: false,
        })
    }

    async fn validate_user(&self, _: SnowflakeId) -> Result<(), SecurityError> {
        Ok(())
    }

    async fn platform_access(&self, user_id: SnowflakeId) -> Result<(), SecurityError> {
        if self.platform && user_id == self.user_id {
            Ok(())
        } else {
            Err(SecurityError::Forbidden)
        }
    }

    async fn membership(
        &self,
        user: SnowflakeId,
        _: SnowflakeId,
    ) -> Result<SnowflakeId, SecurityError> {
        if user == self.user_id {
            Ok(self.member_id)
        } else {
            Err(SecurityError::TenantDenied)
        }
    }

    async fn authorize(&self, _: &Principal, _: &str) -> Result<(), SecurityError> {
        Ok(())
    }
}

async fn tenant_principal(
    user_id: SnowflakeId,
    tenant_id: SnowflakeId,
    member_id: SnowflakeId,
) -> Principal {
    Security::new(FixtureBackend {
        user_id,
        tenant_id: Some(tenant_id),
        member_id,
        platform: false,
    })
    .establish(RoutePolicy::Tenant, Some("fixture"))
    .await
    .unwrap()
    .unwrap()
}

async fn platform_principal(user_id: SnowflakeId) -> Principal {
    Security::new(FixtureBackend {
        user_id,
        tenant_id: None,
        member_id: user_id,
        platform: true,
    })
    .establish(RoutePolicy::Platform, Some("fixture"))
    .await
    .unwrap()
    .unwrap()
}

fn snowflake(value: i64) -> SnowflakeId {
    SnowflakeId::try_from(value).unwrap()
}

fn fixture_id(value: i64) -> Result<SnowflakeId, FixtureError> {
    SnowflakeId::try_from(value).map_err(|_| FixtureError::Internal)
}

impl OwnerOnlyFixture {
    fn new(services: Arc<Services>) -> Self {
        Self {
            pool: services.pool.clone(),
            services,
        }
    }

    fn trusted_target(
        principal: &Principal,
        explicit_tenant_id: Option<SnowflakeId>,
    ) -> Result<SnowflakeId, FixtureError> {
        match principal.scope() {
            PrincipalScope::Tenant => principal
                .tenant()
                .map(|context| context.tenant_id())
                .ok_or(FixtureError::NotFound),
            PrincipalScope::Platform => explicit_tenant_id.ok_or(FixtureError::NotFound),
            PrincipalScope::Authenticated | PrincipalScope::Internal => Err(FixtureError::NotFound),
        }
    }

    fn authorize_row(
        &self,
        principal: &Principal,
        document: &OwnerDocument,
    ) -> Result<(), FixtureError> {
        self.services
            .authorization
            .ensure_ownership(
                principal,
                fixture_id(document.tenant_id)?,
                Some(fixture_id(document.owner_id)?),
                OwnershipRule::OwnerOnly,
            )
            .map_err(|_| FixtureError::NotFound)
    }

    async fn read(
        &self,
        principal: &Principal,
        explicit_tenant_id: Option<SnowflakeId>,
        id: SnowflakeId,
        untrusted: UntrustedFields,
    ) -> Result<OwnerDocument, FixtureError> {
        let _ = (untrusted.tenant_id, untrusted.owner_id);
        let target = Self::trusted_target(principal, explicit_tenant_id)?;
        let document = sqlx::query_as::<_, OwnerDocument>(
            "SELECT id, tenant_id, owner_id, name, status \
             FROM owner_only_documents WHERE tenant_id = $1 AND id = $2",
        )
        .bind(target.get())
        .bind(id.get())
        .fetch_optional(&self.pool)
        .await
        .map_err(|_| FixtureError::Internal)?
        .ok_or(FixtureError::NotFound)?;
        self.authorize_row(principal, &document)?;
        Ok(document)
    }

    async fn update(
        &self,
        principal: &Principal,
        explicit_tenant_id: Option<SnowflakeId>,
        id: SnowflakeId,
        name: &str,
        untrusted: UntrustedFields,
    ) -> Result<OwnerDocument, FixtureError> {
        let _ = (untrusted.tenant_id, untrusted.owner_id);
        let name = name.trim();
        if name.is_empty() {
            return Err(FixtureError::Invalid);
        }
        let target = Self::trusted_target(principal, explicit_tenant_id)?;
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| FixtureError::Internal)?;
        let document = sqlx::query_as::<_, OwnerDocument>(
            "SELECT id, tenant_id, owner_id, name, status \
             FROM owner_only_documents WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
        )
        .bind(target.get())
        .bind(id.get())
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| FixtureError::Internal)?
        .ok_or(FixtureError::NotFound)?;
        if let Err(error) = self.authorize_row(principal, &document) {
            let _ = tx.rollback().await;
            return Err(error);
        }
        let updated = sqlx::query_as::<_, OwnerDocument>(
            "UPDATE owner_only_documents \
             SET name = $4, updated_at = NOW() \
             WHERE tenant_id = $1 AND id = $2 AND owner_id = $3 \
             RETURNING id, tenant_id, owner_id, name, status",
        )
        .bind(target.get())
        .bind(id.get())
        .bind(document.owner_id)
        .bind(name)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| FixtureError::Internal)?;
        let Some(updated) = updated else {
            let _ = tx.rollback().await;
            return Err(FixtureError::NotFound);
        };
        tx.commit().await.map_err(|_| FixtureError::Internal)?;
        Ok(updated)
    }

    async fn set_status(
        &self,
        principal: &Principal,
        explicit_tenant_id: Option<SnowflakeId>,
        id: SnowflakeId,
        status: &str,
        untrusted: UntrustedFields,
    ) -> Result<OwnerDocument, FixtureError> {
        let _ = (untrusted.tenant_id, untrusted.owner_id);
        let target = Self::trusted_target(principal, explicit_tenant_id)?;
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| FixtureError::Internal)?;
        let document = sqlx::query_as::<_, OwnerDocument>(
            "SELECT id, tenant_id, owner_id, name, status \
             FROM owner_only_documents WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
        )
        .bind(target.get())
        .bind(id.get())
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| FixtureError::Internal)?
        .ok_or(FixtureError::NotFound)?;
        if let Err(error) = self.authorize_row(principal, &document) {
            let _ = tx.rollback().await;
            return Err(error);
        }
        let updated = sqlx::query_as::<_, OwnerDocument>(
            "UPDATE owner_only_documents \
             SET status = $4, updated_at = NOW() \
             WHERE tenant_id = $1 AND id = $2 AND owner_id = $3 \
             RETURNING id, tenant_id, owner_id, name, status",
        )
        .bind(target.get())
        .bind(id.get())
        .bind(document.owner_id)
        .bind(status)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| FixtureError::Internal)?;
        let Some(updated) = updated else {
            let _ = tx.rollback().await;
            return Err(FixtureError::NotFound);
        };
        tx.commit().await.map_err(|_| FixtureError::Internal)?;
        Ok(updated)
    }

    async fn delete(
        &self,
        principal: &Principal,
        explicit_tenant_id: Option<SnowflakeId>,
        id: SnowflakeId,
        untrusted: UntrustedFields,
    ) -> Result<OwnerDocument, FixtureError> {
        self.set_status(principal, explicit_tenant_id, id, "deleted", untrusted)
            .await
    }

    async fn restore(
        &self,
        principal: &Principal,
        explicit_tenant_id: Option<SnowflakeId>,
        id: SnowflakeId,
        untrusted: UntrustedFields,
    ) -> Result<OwnerDocument, FixtureError> {
        self.set_status(principal, explicit_tenant_id, id, "active", untrusted)
            .await
    }

    async fn batch_update(
        &self,
        principal: &Principal,
        explicit_tenant_id: Option<SnowflakeId>,
        ids: &[SnowflakeId],
        name: &str,
        untrusted: UntrustedFields,
    ) -> Result<usize, FixtureError> {
        let _ = (untrusted.tenant_id, untrusted.owner_id);
        let name = name.trim();
        if name.is_empty() || ids.is_empty() {
            return Err(FixtureError::Invalid);
        }
        let unique: HashSet<i64> = ids.iter().map(|id| id.get()).collect();
        if unique.len() != ids.len() {
            return Err(FixtureError::Invalid);
        }
        let target = Self::trusted_target(principal, explicit_tenant_id)?;
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| FixtureError::Internal)?;
        let expected: Vec<i64> = unique.into_iter().collect();
        let documents = sqlx::query_as::<_, OwnerDocument>(
            "SELECT id, tenant_id, owner_id, name, status \
             FROM owner_only_documents \
             WHERE tenant_id = $1 AND id = ANY($2) ORDER BY id FOR UPDATE",
        )
        .bind(target.get())
        .bind(&expected)
        .fetch_all(&mut *tx)
        .await
        .map_err(|_| FixtureError::Internal)?;
        if documents.len() != expected.len() {
            let _ = tx.rollback().await;
            return Err(FixtureError::NotFound);
        }
        for document in &documents {
            if let Err(error) = self.authorize_row(principal, document) {
                let _ = tx.rollback().await;
                return Err(error);
            }
        }
        for document in &documents {
            let result = sqlx::query(
                "UPDATE owner_only_documents \
                 SET name = $4, updated_at = NOW() \
                 WHERE tenant_id = $1 AND id = $2 AND owner_id = $3",
            )
            .bind(target.get())
            .bind(document.id)
            .bind(document.owner_id)
            .bind(name)
            .execute(&mut *tx)
            .await
            .map_err(|_| FixtureError::Internal)?;
            if result.rows_affected() != 1 {
                let _ = tx.rollback().await;
                return Err(FixtureError::NotFound);
            }
        }
        tx.commit().await.map_err(|_| FixtureError::Internal)?;
        Ok(documents.len())
    }

    async fn batch_set_status(
        &self,
        principal: &Principal,
        explicit_tenant_id: Option<SnowflakeId>,
        ids: &[SnowflakeId],
        status: &str,
        untrusted: UntrustedFields,
    ) -> Result<usize, FixtureError> {
        let _ = (untrusted.tenant_id, untrusted.owner_id);
        if ids.is_empty() {
            return Err(FixtureError::Invalid);
        }
        let unique: HashSet<i64> = ids.iter().map(|id| id.get()).collect();
        if unique.len() != ids.len() {
            return Err(FixtureError::Invalid);
        }
        let target = Self::trusted_target(principal, explicit_tenant_id)?;
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| FixtureError::Internal)?;
        let expected: Vec<i64> = unique.into_iter().collect();
        let documents = sqlx::query_as::<_, OwnerDocument>(
            "SELECT id, tenant_id, owner_id, name, status \
             FROM owner_only_documents \
             WHERE tenant_id = $1 AND id = ANY($2) ORDER BY id FOR UPDATE",
        )
        .bind(target.get())
        .bind(&expected)
        .fetch_all(&mut *tx)
        .await
        .map_err(|_| FixtureError::Internal)?;
        if documents.len() != expected.len() {
            let _ = tx.rollback().await;
            return Err(FixtureError::NotFound);
        }
        for document in &documents {
            if let Err(error) = self.authorize_row(principal, document) {
                let _ = tx.rollback().await;
                return Err(error);
            }
        }
        for document in &documents {
            let result = sqlx::query(
                "UPDATE owner_only_documents \
                 SET status = $4, updated_at = NOW() \
                 WHERE tenant_id = $1 AND id = $2 AND owner_id = $3",
            )
            .bind(target.get())
            .bind(document.id)
            .bind(document.owner_id)
            .bind(status)
            .execute(&mut *tx)
            .await
            .map_err(|_| FixtureError::Internal)?;
            if result.rows_affected() != 1 {
                let _ = tx.rollback().await;
                return Err(FixtureError::NotFound);
            }
        }
        tx.commit().await.map_err(|_| FixtureError::Internal)?;
        Ok(documents.len())
    }

    async fn batch_delete(
        &self,
        principal: &Principal,
        explicit_tenant_id: Option<SnowflakeId>,
        ids: &[SnowflakeId],
        untrusted: UntrustedFields,
    ) -> Result<usize, FixtureError> {
        self.batch_set_status(principal, explicit_tenant_id, ids, "deleted", untrusted)
            .await
    }

    async fn batch_restore(
        &self,
        principal: &Principal,
        explicit_tenant_id: Option<SnowflakeId>,
        ids: &[SnowflakeId],
        untrusted: UntrustedFields,
    ) -> Result<usize, FixtureError> {
        self.batch_set_status(principal, explicit_tenant_id, ids, "active", untrusted)
            .await
    }

    fn push_scope(
        query: &mut QueryBuilder<Postgres>,
        tenant_id: SnowflakeId,
        owner_id: SnowflakeId,
    ) {
        query
            .push(" WHERE tenant_id = ")
            .push_bind(tenant_id.get())
            .push(" AND owner_id = ")
            .push_bind(owner_id.get());
    }

    fn push_scope_and_search(
        query: &mut QueryBuilder<Postgres>,
        tenant_id: SnowflakeId,
        owner_id: SnowflakeId,
        search: &str,
    ) {
        Self::push_scope(query, tenant_id, owner_id);
        let search = search.trim();
        if !search.is_empty() {
            query
                .push(" AND name ILIKE ")
                .push_bind(format!("%{search}%"));
        }
    }

    async fn search(
        &self,
        principal: &Principal,
        explicit_tenant_id: Option<SnowflakeId>,
        search: &str,
        untrusted: UntrustedFields,
        page: PageRequest,
    ) -> Result<(Vec<OwnerDocument>, Pagination), FixtureError> {
        let _ = (untrusted.tenant_id, untrusted.owner_id);
        let target = Self::trusted_target(principal, explicit_tenant_id)?;
        let owner = principal.identity().user_id();
        let offset = page.offset(100_000).map_err(|_| FixtureError::Invalid)?;
        let sort = page
            .sort_columns(&["name", "id"])
            .map_err(|_| FixtureError::Invalid)?;
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| FixtureError::Internal)?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
            .execute(&mut *tx)
            .await
            .map_err(|_| FixtureError::Internal)?;
        let mut count_query =
            QueryBuilder::<Postgres>::new("SELECT count(*) FROM owner_only_documents");
        Self::push_scope_and_search(&mut count_query, target, owner, search);
        let total: i64 = count_query
            .build_query_scalar()
            .fetch_one(&mut *tx)
            .await
            .map_err(|_| FixtureError::Internal)?;
        let total = u64::try_from(total).map_err(|_| FixtureError::Internal)?;
        let mut page_query = QueryBuilder::<Postgres>::new(
            "SELECT id, tenant_id, owner_id, name, status FROM owner_only_documents",
        );
        Self::push_scope_and_search(&mut page_query, target, owner, search);
        page_query.push(" ORDER BY ");
        for (index, (column, descending)) in sort.iter().enumerate() {
            if index > 0 {
                page_query.push(", ");
            }
            page_query.push(*column);
            page_query.push(if *descending { " DESC" } else { " ASC" });
        }
        page_query
            .push(" LIMIT ")
            .push_bind(i64::from(page.page_size));
        page_query
            .push(" OFFSET ")
            .push_bind(i64::try_from(offset).map_err(|_| FixtureError::Internal)?);
        let documents = page_query
            .build_query_as::<OwnerDocument>()
            .fetch_all(&mut *tx)
            .await
            .map_err(|_| FixtureError::Internal)?;
        tx.commit().await.map_err(|_| FixtureError::Internal)?;
        Ok((documents, page.pagination(total)))
    }

    async fn stats(
        &self,
        principal: &Principal,
        explicit_tenant_id: Option<SnowflakeId>,
        search: &str,
        untrusted: UntrustedFields,
    ) -> Result<u64, FixtureError> {
        let _ = (untrusted.tenant_id, untrusted.owner_id);
        let target = Self::trusted_target(principal, explicit_tenant_id)?;
        let owner = principal.identity().user_id();
        let mut query = QueryBuilder::<Postgres>::new("SELECT count(*) FROM owner_only_documents");
        Self::push_scope_and_search(&mut query, target, owner, search);
        let count: i64 = query
            .build_query_scalar()
            .fetch_one(&self.pool)
            .await
            .map_err(|_| FixtureError::Internal)?;
        u64::try_from(count).map_err(|_| FixtureError::Internal)
    }

    async fn export(
        &self,
        principal: &Principal,
        explicit_tenant_id: Option<SnowflakeId>,
        search: &str,
        untrusted: UntrustedFields,
    ) -> Result<Vec<OwnerDocument>, FixtureError> {
        let _ = (untrusted.tenant_id, untrusted.owner_id);
        let target = Self::trusted_target(principal, explicit_tenant_id)?;
        let owner = principal.identity().user_id();
        let mut query = QueryBuilder::<Postgres>::new(
            "SELECT id, tenant_id, owner_id, name, status FROM owner_only_documents",
        );
        Self::push_scope_and_search(&mut query, target, owner, search);
        query.push(" ORDER BY id");
        query
            .build_query_as::<OwnerDocument>()
            .fetch_all(&self.pool)
            .await
            .map_err(|_| FixtureError::Internal)
    }
}

async fn seed_document(
    pool: &PgPool,
    id: SnowflakeId,
    tenant_id: SnowflakeId,
    owner_id: SnowflakeId,
    name: &str,
) -> OwnerDocument {
    sqlx::query_as::<_, OwnerDocument>(
        "INSERT INTO owner_only_documents (id, tenant_id, owner_id, name, status) \
         VALUES ($1, $2, $3, $4, 'active') \
         RETURNING id, tenant_id, owner_id, name, status",
    )
    .bind(id.get())
    .bind(tenant_id.get())
    .bind(owner_id.get())
    .bind(name)
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn stored_document(pool: &PgPool, id: i64) -> OwnerDocument {
    sqlx::query_as::<_, OwnerDocument>(
        "SELECT id, tenant_id, owner_id, name, status \
         FROM owner_only_documents WHERE id = $1",
    )
    .bind(id)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn owner_only_fixture_checks_trusted_rows_for_single_and_batch_operations(pool: PgPool) {
    sqlx::raw_sql(include_str!("fixtures/owner_only.sql"))
        .execute(&pool)
        .await
        .unwrap();
    let ids = common::ids();
    let services = common::services(pool.clone(), ids.clone());
    let fixture = OwnerOnlyFixture::new(services.clone());
    let tenant_a = ids.next_id().unwrap();
    let tenant_b = ids.next_id().unwrap();
    let alice = ids.next_id().unwrap();
    let bob = ids.next_id().unwrap();
    let platform_user = ids.next_id().unwrap();
    let alice_principal = tenant_principal(alice, tenant_a, ids.next_id().unwrap()).await;
    let platform_principal = platform_principal(platform_user).await;

    let alice_one =
        seed_document(&pool, ids.next_id().unwrap(), tenant_a, alice, "alice one").await;
    let alice_two =
        seed_document(&pool, ids.next_id().unwrap(), tenant_a, alice, "alice two").await;
    let bob_one = seed_document(&pool, ids.next_id().unwrap(), tenant_a, bob, "bob one").await;
    let alice_other_tenant = seed_document(
        &pool,
        ids.next_id().unwrap(),
        tenant_b,
        alice,
        "alice other tenant",
    )
    .await;

    let forged = UntrustedFields {
        tenant_id: Some(tenant_b),
        owner_id: Some(bob),
    };
    assert_eq!(
        fixture
            .read(&alice_principal, None, snowflake(alice_one.id), forged,)
            .await
            .unwrap(),
        alice_one
    );
    assert_eq!(
        fixture
            .read(&alice_principal, None, snowflake(bob_one.id), forged)
            .await,
        Err(FixtureError::NotFound)
    );
    assert_eq!(
        fixture
            .read(
                &alice_principal,
                None,
                snowflake(alice_other_tenant.id),
                forged,
            )
            .await,
        Err(FixtureError::NotFound)
    );
    assert_eq!(
        fixture
            .read(
                &platform_principal,
                Some(tenant_a),
                snowflake(bob_one.id),
                UntrustedFields {
                    owner_id: Some(platform_user),
                    ..Default::default()
                },
            )
            .await,
        Err(FixtureError::NotFound)
    );

    let updated = fixture
        .update(
            &alice_principal,
            None,
            snowflake(alice_one.id),
            "  alice renamed  ",
            forged,
        )
        .await
        .unwrap();
    assert_eq!(updated.name, "alice renamed");
    let stored = stored_document(&pool, alice_one.id).await;
    assert_eq!(stored.tenant_id, tenant_a.get());
    assert_eq!(stored.owner_id, alice.get());
    assert_eq!(stored.name, "alice renamed");

    assert_eq!(
        fixture
            .update(
                &alice_principal,
                None,
                snowflake(bob_one.id),
                "hacked",
                forged
            )
            .await,
        Err(FixtureError::NotFound)
    );
    assert_eq!(
        fixture
            .update(
                &platform_principal,
                Some(tenant_a),
                snowflake(bob_one.id),
                "platform hacked",
                UntrustedFields::default(),
            )
            .await,
        Err(FixtureError::NotFound)
    );
    assert_eq!(stored_document(&pool, bob_one.id).await.name, "bob one");

    assert_eq!(
        fixture
            .delete(&alice_principal, None, snowflake(bob_one.id), forged)
            .await,
        Err(FixtureError::NotFound)
    );
    assert_eq!(stored_document(&pool, bob_one.id).await.status, "active");
    let deleted = fixture
        .delete(&alice_principal, None, snowflake(alice_one.id), forged)
        .await
        .unwrap();
    assert_eq!(deleted.status, "deleted");
    assert_eq!(
        fixture
            .restore(&alice_principal, None, snowflake(bob_one.id), forged)
            .await,
        Err(FixtureError::NotFound)
    );
    let restored = fixture
        .restore(&alice_principal, None, snowflake(alice_one.id), forged)
        .await
        .unwrap();
    assert_eq!(restored.status, "active");

    let mixed_same_tenant = [snowflake(alice_one.id), snowflake(bob_one.id)];
    assert_eq!(
        fixture
            .batch_update(
                &alice_principal,
                None,
                &mixed_same_tenant,
                "batch hacked",
                forged,
            )
            .await,
        Err(FixtureError::NotFound)
    );
    assert_eq!(
        stored_document(&pool, alice_one.id).await.name,
        "alice renamed"
    );
    assert_eq!(stored_document(&pool, bob_one.id).await.name, "bob one");

    let mixed_cross_tenant = [snowflake(alice_one.id), snowflake(alice_other_tenant.id)];
    assert_eq!(
        fixture
            .batch_delete(&alice_principal, None, &mixed_cross_tenant, forged)
            .await,
        Err(FixtureError::NotFound)
    );
    assert_eq!(stored_document(&pool, alice_one.id).await.status, "active");

    let owned_batch = [snowflake(alice_one.id), snowflake(alice_two.id)];
    assert_eq!(
        fixture
            .batch_update(
                &platform_principal,
                Some(tenant_a),
                &[snowflake(alice_one.id)],
                "platform batch hacked",
                UntrustedFields::default(),
            )
            .await,
        Err(FixtureError::NotFound)
    );
    assert_eq!(
        stored_document(&pool, alice_one.id).await.name,
        "alice renamed"
    );
    assert_eq!(
        fixture
            .batch_update(
                &alice_principal,
                None,
                &owned_batch,
                "batch updated",
                forged,
            )
            .await,
        Ok(2)
    );
    assert_eq!(
        stored_document(&pool, alice_one.id).await.name,
        "batch updated"
    );
    assert_eq!(
        stored_document(&pool, alice_two.id).await.name,
        "batch updated"
    );
    assert_eq!(
        fixture
            .batch_delete(&alice_principal, None, &owned_batch, forged)
            .await,
        Ok(2)
    );
    assert_eq!(stored_document(&pool, alice_one.id).await.status, "deleted");
    assert_eq!(stored_document(&pool, alice_two.id).await.status, "deleted");
    assert_eq!(
        fixture
            .batch_restore(&alice_principal, None, &owned_batch, forged)
            .await,
        Ok(2)
    );
    assert_eq!(stored_document(&pool, alice_two.id).await.status, "active");
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn owner_only_queries_and_existing_services_share_scope_predicates(pool: PgPool) {
    sqlx::raw_sql(include_str!("fixtures/owner_only.sql"))
        .execute(&pool)
        .await
        .unwrap();
    let ids = common::ids();
    let services = common::services(pool.clone(), ids.clone());
    let fixture = OwnerOnlyFixture::new(services.clone());
    let actor = || AuditActor {
        request_id: RequestId::now_v7(),
        actor_id: ids.next_id().unwrap(),
    };
    let tenant_a = services
        .tenant
        .create(
            NewTenant {
                code: "owner.scope.a".into(),
                name: "Owner Scope A".into(),
            },
            actor(),
        )
        .await
        .unwrap();
    let tenant_b = services
        .tenant
        .create(
            NewTenant {
                code: "owner.scope.b".into(),
                name: "Owner Scope B".into(),
            },
            actor(),
        )
        .await
        .unwrap();
    let alice = services
        .user
        .create(
            NewUser {
                username: "owner.scope.alice".into(),
                email: "owner.scope.alice@example.com".into(),
                display_name: None,
            },
            actor(),
        )
        .await
        .unwrap();
    let bob = services
        .user
        .create(
            NewUser {
                username: "owner.scope.bob".into(),
                email: "owner.scope.bob@example.com".into(),
                display_name: None,
            },
            actor(),
        )
        .await
        .unwrap();
    let platform_user = services
        .user
        .create(
            NewUser {
                username: "owner.scope.platform".into(),
                email: "owner.scope.platform@example.com".into(),
                display_name: None,
            },
            actor(),
        )
        .await
        .unwrap();
    let alice_a_member = services
        .member_commands
        .add_for_platform(tenant_a.id, NewMember { user_id: alice.id }, actor())
        .await
        .unwrap();
    let bob_a_member = services
        .member_commands
        .add_for_platform(tenant_a.id, NewMember { user_id: bob.id }, actor())
        .await
        .unwrap();
    let bob_b_member = services
        .member_commands
        .add_for_platform(tenant_b.id, NewMember { user_id: bob.id }, actor())
        .await
        .unwrap();
    let alice_principal = tenant_principal(alice.id, tenant_a.id, alice_a_member.id).await;
    let bob_principal = tenant_principal(bob.id, tenant_a.id, bob_a_member.id).await;
    let platform_principal = platform_principal(platform_user.id).await;

    let alice_a_one = seed_document(
        &pool,
        ids.next_id().unwrap(),
        tenant_a.id,
        alice.id,
        "alice report one",
    )
    .await;
    let alice_a_two = seed_document(
        &pool,
        ids.next_id().unwrap(),
        tenant_a.id,
        alice.id,
        "alice report two",
    )
    .await;
    let bob_a_one = seed_document(
        &pool,
        ids.next_id().unwrap(),
        tenant_a.id,
        bob.id,
        "bob report",
    )
    .await;
    let alice_b_one = seed_document(
        &pool,
        ids.next_id().unwrap(),
        tenant_b.id,
        alice.id,
        "alice report other tenant",
    )
    .await;
    let platform_a_one = seed_document(
        &pool,
        ids.next_id().unwrap(),
        tenant_a.id,
        platform_user.id,
        "platform report",
    )
    .await;
    let forged = UntrustedFields {
        tenant_id: Some(tenant_b.id),
        owner_id: Some(bob.id),
    };

    let (first_page, pagination) = fixture
        .search(
            &alice_principal,
            None,
            "report",
            forged,
            PageRequest {
                page: 1,
                page_size: 1,
                sort: Some("name".into()),
            },
        )
        .await
        .unwrap();
    assert_eq!(
        first_page.iter().map(|doc| doc.id).collect::<Vec<_>>(),
        vec![alice_a_one.id]
    );
    assert_eq!(pagination.total, 2);
    assert_eq!(pagination.total_pages, 2);
    assert!(pagination.has_next);
    let (second_page, pagination) = fixture
        .search(
            &alice_principal,
            None,
            "report",
            forged,
            PageRequest {
                page: 2,
                page_size: 1,
                sort: Some("name".into()),
            },
        )
        .await
        .unwrap();
    assert_eq!(
        second_page.iter().map(|doc| doc.id).collect::<Vec<_>>(),
        vec![alice_a_two.id]
    );
    assert_eq!(pagination.total, 2);
    assert!(!pagination.has_next);
    assert_eq!(
        fixture
            .stats(&alice_principal, None, "report", forged)
            .await
            .unwrap(),
        2
    );
    assert_eq!(
        fixture
            .export(&alice_principal, None, "report", forged)
            .await
            .unwrap()
            .iter()
            .map(|doc| doc.id)
            .collect::<Vec<_>>(),
        vec![alice_a_one.id, alice_a_two.id]
    );
    assert_eq!(
        fixture
            .stats(&bob_principal, None, "report", forged)
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        fixture
            .export(&bob_principal, None, "report", forged)
            .await
            .unwrap()
            .iter()
            .map(|doc| doc.id)
            .collect::<Vec<_>>(),
        vec![bob_a_one.id]
    );
    assert_eq!(
        fixture
            .export(
                &platform_principal,
                Some(tenant_a.id),
                "report",
                UntrustedFields {
                    tenant_id: Some(tenant_b.id),
                    owner_id: Some(bob.id),
                },
            )
            .await
            .unwrap()
            .iter()
            .map(|doc| doc.id)
            .collect::<Vec<_>>(),
        vec![platform_a_one.id]
    );
    assert_eq!(
        fixture
            .stats(
                &platform_principal,
                Some(tenant_b.id),
                "report",
                UntrustedFields::default(),
            )
            .await
            .unwrap(),
        0
    );
    assert_ne!(alice_b_one.id, 0);

    services
        .member_commands
        .update_for_platform(
            tenant_a.id,
            bob_a_member.id,
            MemberChanges {
                status: Some(MemberStatus::Disabled),
            },
            actor(),
        )
        .await
        .unwrap();
    let (active_members, active_page) = services
        .member_commands
        .list_for_platform(
            tenant_a.id,
            MemberFilter {
                status: Some(MemberStatus::Active),
            },
            PageRequest {
                page: 1,
                page_size: 1,
                sort: Some("created_at".into()),
            },
        )
        .await
        .unwrap();
    assert_eq!(
        active_members
            .iter()
            .map(|member| member.id)
            .collect::<Vec<_>>(),
        vec![alice_a_member.id]
    );
    assert_eq!(active_page.total, 1);
    let (tenant_b_members, tenant_b_page) = services
        .member_commands
        .list_for_platform(
            tenant_b.id,
            MemberFilter::default(),
            PageRequest {
                page: 1,
                page_size: 1,
                sort: Some("created_at".into()),
            },
        )
        .await
        .unwrap();
    assert_eq!(
        tenant_b_members
            .iter()
            .map(|member| member.id)
            .collect::<Vec<_>>(),
        vec![bob_b_member.id]
    );
    assert_eq!(tenant_b_page.total, 1);
    assert!(matches!(
        services
            .member_commands
            .get_for_platform(tenant_a.id, bob_b_member.id)
            .await,
        Err(iam_api::MemberError::NotFound)
    ));
    assert!(matches!(
        services
            .member_commands
            .update_for_platform(
                tenant_a.id,
                bob_b_member.id,
                MemberChanges {
                    status: Some(MemberStatus::Active),
                },
                actor(),
            )
            .await,
        Err(iam_api::MemberError::NotFound)
    ));
    assert!(matches!(
        services
            .member_commands
            .restore_for_platform(tenant_a.id, bob_b_member.id, actor())
            .await,
        Err(iam_api::MemberError::NotFound)
    ));

    let (active_users, user_page) = services
        .user
        .list(
            UserFilter {
                status: Some(UserStatus::Active),
            },
            PageRequest {
                page: 1,
                page_size: 2,
                sort: Some("username".into()),
            },
        )
        .await
        .unwrap();
    assert_eq!(active_users.len(), 2);
    assert_eq!(user_page.total, 4);
    assert_eq!(active_users[0].username, "owner.scope.alice");
    let (active_tenants, tenant_page) = services
        .tenant
        .list(
            TenantFilter::default(),
            PageRequest {
                page: 1,
                page_size: 1,
                sort: Some("code".into()),
            },
        )
        .await
        .unwrap();
    assert_eq!(active_tenants.len(), 1);
    assert_eq!(active_tenants[0].code, "default");
    assert_eq!(tenant_page.total, 3);
}
