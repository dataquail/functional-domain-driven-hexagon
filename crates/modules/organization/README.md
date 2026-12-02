# The organization module

The port of `packages/server/src/modules/organization/`: organizations, their memberships,
invitations and per-organization roles. It reaches `role` (whether a caller is a super-admin) and
`user` (members' emails), each through an ACL adapter over that module's published query subset.

| Crate                         | What it holds                                                                                                            |
| ----------------------------- | ------------------------------------------------------------------------------------------------------------------------ |
| `organization-domain`         | the `organization`, `membership`, `invitation` and `organization_roles` aggregates, `InvitationAcceptance`, the ports    |
| `organization-application`    | 12 commands, 7 queries (two of them policy-queries) and the `organization` / `organizationCollection` policies           |
| `organization-infrastructure` | four repositories, the `PlatformRoles` and `UsersLookup` ACL adapters, the `InvitationMailer` client                     |
| `organization-interface`      | the `organization`, `organizationAdmin`, `invitations` and `cliOrganization` endpoints, and the invitation event adapter |
| `organization-module`         | `OrganizationModule::new(runtime, &RoleModule, &UserModule, OrganizationEnvironment)`                                    |
| `organization-imports`        | `role_access_queries`, `user_access_queries`                                                                             |
| `organization-exports`        | the peer surface, below                                                                                                  |

## Peer surface (`organization-exports`)

- `organization_access_queries::OrganizationAccessQueries` — a `subset!` of `OrganizationQueryGroup`
  holding `FindMembershipQuery` and `FindUserOrganizationRolesQuery`, with their views
  (`MembershipView`, `UserOrganizationRolesView`). A peer's ACL adapter builds a dispatcher over it
  with `organization.queries.subset()`, so it can dispatch nothing else.
- `organization_access_domain_events::OrganizationCreated` — the event a peer reacts to.

## Authorization

The module registers two resources, through the app's policy hook (`crates/app/README.md`):

| Resource                 | Scoped by        | `read`                 | `update`                  | `delete`    |
| ------------------------ | ---------------- | ---------------------- | ------------------------- | ----------- |
| `organization`           | `OrganizationId` | super-admin, or member | super-admin, or org admin | super-admin |
| `organizationCollection` | —                | super-admin            | —                         | —           |

`OrganizationModule::policies()` is the contribution and `OrganizationModule::resolver()` loads an
`organization` through `FindOrganizationByIdQuery`. An unknown id is `ResourceMissing`, which every
endpoint answers as the contract's `OrganizationNotFoundError`.

A check fails with the lookup's own `Failure<PersistenceUnavailable>`: a store that is down
answers 503, and a lookup that died answers an empty 500, as in the TypeScript.

## Invitation mail

`InvitationIssued` and `InvitationReissued` are subscribed after commit under the stable name
`organization.sendInvitationEmail`. The adapter dispatches `SendInvitationEmailCommand` through the
module's own command dispatcher, because the app's bus is built after the modules. A second
subscription under that name (the module built twice on one runtime) is refused:
`OrganizationModule::new` returns the `DuplicateSubscriptionName`, which fails assembly as
`AssemblyError::Subscription`. The mail links
to `${APP_URL}/invitations/${token}`, and `app_url` comes from the app's `Config`.
