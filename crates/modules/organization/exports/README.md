# `organization-exports`

The organization module's peer surface. A peer names it only from its own `-imports` crate.

```rust
pub mod organization_access_queries {
    // subset! OrganizationAccessQueries = OrganizationQueryGroup {
    //     FindMembershipQuery, FindUserOrganizationRolesQuery }
    // + MembershipView, UserOrganizationRolesView
}
pub mod organization_access_domain_events {
    // OrganizationCreated
}
```

Both queries are policy-queries: a peer's authorization asks whether a user is a member of an
organization and which organization roles they hold. A peer's ACL adapter reaches them through
`Dispatcher<OrganizationAccessQueries>`, built from `organization.queries.subset()`. No other
message, no Layer-equivalent and no constructor is published.
