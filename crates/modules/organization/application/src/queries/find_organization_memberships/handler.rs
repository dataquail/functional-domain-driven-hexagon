use std::collections::{HashMap, HashSet};

use cqrs::HandlerResult;
use database::rows::{MembershipRow, OrganizationRoleRow};
use database::{Database, translate_database_errors};
use kernel::ddd::UserId;
use organization_domain::ports::acl::users_lookup_acl::UsersLookup;

use super::query::{FindOrganizationMembershipsQuery, OrganizationMemberView};

/// Emails come from the user module through `UsersLookup`, never a cross-schema join. A member
/// the lookup cannot resolve is left out rather than shown without an email.
#[tracing::instrument(name = "findOrganizationMembershipsHandler", skip_all)]
pub async fn find_organization_memberships_handler(
    database: &Database,
    users_lookup: &dyn UsersLookup,
    query: FindOrganizationMembershipsQuery,
) -> HandlerResult<FindOrganizationMembershipsQuery> {
    let organization_id = query.organization_id.into_uuid();
    let memberships: Vec<MembershipRow> = database
        .rows(
            r#"SELECT * FROM "organization".memberships WHERE organization_id = $1
               ORDER BY created_at ASC"#,
            &[&organization_id],
        )
        .await
        .map_err(translate_database_errors)?;
    let admins: Vec<OrganizationRoleRow> = database
        .rows(
            r#"SELECT organization_id, user_id, role, issued_by, created_at
               FROM "organization".organization_roles
               WHERE organization_id = $1 AND role = 'admin'"#,
            &[&organization_id],
        )
        .await
        .map_err(translate_database_errors)?;
    let admin_ids: HashSet<UserId> = admins.iter().map(|row| UserId::new(row.user_id)).collect();

    let member_ids: Vec<UserId> = memberships
        .iter()
        .map(|row| UserId::new(row.user_id))
        .collect();
    let emails: HashMap<UserId, String> = users_lookup
        .find_by_ids(&member_ids)
        .await?
        .into_iter()
        .map(|user| (user.user_id, user.email))
        .collect();

    Ok(memberships
        .into_iter()
        .filter_map(|row| {
            let user_id = UserId::new(row.user_id);
            emails.get(&user_id).map(|email| OrganizationMemberView {
                user_id,
                email: email.clone(),
                joined_at: row.created_at,
                is_admin: admin_ids.contains(&user_id),
            })
        })
        .collect())
}
