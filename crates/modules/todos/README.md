# The todos module

The port of `packages/server/src/modules/todos/`: an organization's todos. It reaches
`organization` (is the caller a member?) and `role` (is the caller a super-admin?), each through an
ACL adapter over that module's published query subset. No peer reaches todos, so it has no
`-exports` crate.

| Crate                  | What it holds                                                                                               |
| ---------------------- | ----------------------------------------------------------------------------------------------------------- |
| `todos-domain`         | the `todo` aggregate, `TodoNotFound`, the `TodosRepository`, `OrganizationAccess` and `PlatformRoles` ports |
| `todos-application`    | 4 commands, 2 queries and the `todoCollection` / `todo` policies                                            |
| `todos-infrastructure` | the repository, the `OrganizationAccess` and `PlatformRoles` ACL adapters                                   |
| `todos-interface`      | the `todos` and `cliTodos` endpoints                                                                        |
| `todos-module`         | `TodosModule::new(runtime, &OrganizationModule, &RoleModule, TodosEnvironment)`                             |
| `todos-imports`        | `organization_access_queries`, `role_access_queries`                                                        |

## Authorization

The module registers two resources through the app's policy hook (`crates/app/README.md`). Every
action is allowed to a super-admin, or to a member of the todo's organization:

| Resource         | Scoped by                    | Actions            | Resolved by                                     |
| ---------------- | ---------------------------- | ------------------ | ----------------------------------------------- |
| `todoCollection` | `OrganizationId`             | `create`, `read`   | an echo: nothing to load                        |
| `todo`           | `TodoResourceId` (org, todo) | `update`, `delete` | `FindTodoOrganizationQuery`, scoped to both ids |

A todo that does not exist, or lives in another organization, is `ResourceMissing`, which every
endpoint answers as the contract's `TodoNotFoundError` (`CliTodoNotFoundError` on the CLI): tenant
isolation is folded into resolution. The CLI's `complete` is gated as `update`.

The handlers take no unit of work, as in the TypeScript: each runs a single statement.
