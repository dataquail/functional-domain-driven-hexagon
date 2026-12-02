use std::sync::Arc;

use cqrs::{Dispatcher, DispatcherOptions, SpanAttributes, handler, handlers_of};
use database::Database;
use kernel::ports::Clock;
use organization_application::queries::find_all_organizations::handler::find_all_organizations_handler;
use organization_application::queries::find_all_organizations::query::FindAllOrganizationsQuery;
use organization_application::queries::find_membership::handler::find_membership_handler;
use organization_application::queries::find_membership::policy_query::FindMembershipQuery;
use organization_application::queries::find_my_organizations::handler::find_my_organizations_handler;
use organization_application::queries::find_my_organizations::query::FindMyOrganizationsQuery;
use organization_application::queries::find_organization_by_id::handler::find_organization_by_id_handler;
use organization_application::queries::find_organization_by_id::query::FindOrganizationByIdQuery;
use organization_application::queries::find_organization_memberships::handler::find_organization_memberships_handler;
use organization_application::queries::find_organization_memberships::query::FindOrganizationMembershipsQuery;
use organization_application::queries::find_pending_invitations::handler::find_pending_invitations_handler;
use organization_application::queries::find_pending_invitations::query::FindPendingInvitationsQuery;
use organization_application::queries::find_user_organization_roles::handler::find_user_organization_roles_handler;
use organization_application::queries::find_user_organization_roles::policy_query::FindUserOrganizationRolesQuery;
use organization_application::queries::{OrganizationQueryGroup, OrganizationQueryHandlers};
use organization_domain::ports::acl::users_lookup_acl::UsersLookup;

fn span_attributes() -> SpanAttributes<OrganizationQueryGroup> {
    SpanAttributes::new()
        .with(|query: &FindMembershipQuery| {
            vec![
                ("query.userId", query.user_id.to_string().into()),
                (
                    "query.organizationId",
                    query.organization_id.to_string().into(),
                ),
            ]
        })
        .with(|query: &FindOrganizationMembershipsQuery| {
            vec![("organization.id", query.organization_id.to_string().into())]
        })
        .with(|query: &FindAllOrganizationsQuery| {
            vec![
                ("query.page", query.page.into()),
                ("query.pageSize", query.page_size.into()),
                ("query.includeDeleted", query.include_deleted.into()),
            ]
        })
        .with(|query: &FindMyOrganizationsQuery| {
            vec![("query.userId", query.user_id.to_string().into())]
        })
        .with(|query: &FindOrganizationByIdQuery| {
            vec![(
                "query.organizationId",
                query.organization_id.to_string().into(),
            )]
        })
        .with(|query: &FindPendingInvitationsQuery| {
            vec![("organization.id", query.organization_id.to_string().into())]
        })
        .with(|query: &FindUserOrganizationRolesQuery| {
            vec![
                ("query.userId", query.user_id.to_string().into()),
                (
                    "query.organizationId",
                    query.organization_id.to_string().into(),
                ),
            ]
        })
}

pub struct OrganizationQueryDependencies {
    pub database: Database,
    pub users_lookup: Arc<dyn UsersLookup>,
    pub clock: Arc<dyn Clock>,
}

/// This module's slice of the read-side dispatch surface; its two policy-queries also answer the
/// module's own authorization checks and, through a subset, its peers'.
pub fn organization_queries(
    dependencies: OrganizationQueryDependencies,
) -> Dispatcher<OrganizationQueryGroup> {
    let deps = Arc::new(dependencies);
    let (membership, memberships, all, mine, by_id, pending, roles) = (
        Arc::clone(&deps),
        Arc::clone(&deps),
        Arc::clone(&deps),
        Arc::clone(&deps),
        Arc::clone(&deps),
        Arc::clone(&deps),
        deps,
    );
    Dispatcher::new(
        handlers_of(OrganizationQueryHandlers {
            find_membership: handler(move |query: FindMembershipQuery| {
                let deps = Arc::clone(&membership);
                async move { find_membership_handler(&deps.database, query).await }
            }),
            find_organization_memberships: handler(
                move |query: FindOrganizationMembershipsQuery| {
                    let deps = Arc::clone(&memberships);
                    async move {
                        find_organization_memberships_handler(
                            &deps.database,
                            &*deps.users_lookup,
                            query,
                        )
                        .await
                    }
                },
            ),
            find_all_organizations: handler(move |query: FindAllOrganizationsQuery| {
                let deps = Arc::clone(&all);
                async move { find_all_organizations_handler(&deps.database, query).await }
            }),
            find_my_organizations: handler(move |query: FindMyOrganizationsQuery| {
                let deps = Arc::clone(&mine);
                async move { find_my_organizations_handler(&deps.database, query).await }
            }),
            find_organization_by_id: handler(move |query: FindOrganizationByIdQuery| {
                let deps = Arc::clone(&by_id);
                async move { find_organization_by_id_handler(&deps.database, query).await }
            }),
            find_pending_invitations: handler(move |query: FindPendingInvitationsQuery| {
                let deps = Arc::clone(&pending);
                async move {
                    find_pending_invitations_handler(&deps.database, &*deps.clock, query).await
                }
            }),
            find_user_organization_roles: handler(move |query: FindUserOrganizationRolesQuery| {
                let deps = Arc::clone(&roles);
                async move { find_user_organization_roles_handler(&deps.database, query).await }
            }),
        }),
        DispatcherOptions::new().span_attributes(span_attributes()),
    )
}
