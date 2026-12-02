import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import * as DateTime from "effect/DateTime";
import * as Effect from "effect/Effect";
import * as HttpRouter from "effect/http/HttpRouter";
import * as HttpServer from "effect/http/HttpServer";
import * as HttpServerRequest from "effect/http/HttpServerRequest";
import * as HttpApi from "effect/http-api/HttpApi";
import * as HttpApiBuilder from "effect/http-api/HttpApiBuilder";
import * as HttpApiSchema from "effect/http-api/HttpApiSchema";
import * as OpenApi from "effect/http-api/OpenApi";
import * as Layer from "effect/Layer";
import * as Schema from "effect/Schema";
import * as prettier from "prettier";
import * as AuthContract from "../packages/contracts/src/api/AuthContract.ts";
import * as BillingContract from "../packages/contracts/src/api/BillingContract.ts";
import * as CliAuthContract from "../packages/contracts/src/api/CliAuthContract.ts";
import * as CliOrganizationContract from "../packages/contracts/src/api/CliOrganizationContract.ts";
import * as CliTodosContract from "../packages/contracts/src/api/CliTodosContract.ts";
import * as OrganizationContract from "../packages/contracts/src/api/OrganizationContract.ts";
import * as TodosContract from "../packages/contracts/src/api/TodosContract.ts";
import * as UserContract from "../packages/contracts/src/api/UserContract.ts";
import { CliApi } from "../packages/contracts/src/CliApi.ts";
import * as CustomHttpApiError from "../packages/contracts/src/CustomHttpApiError.ts";
import { DomainApi } from "../packages/contracts/src/DomainApi.ts";
import { CurrentUser, UserAuthMiddleware } from "../packages/contracts/src/Policy.ts";
const here = join(dirname(fileURLToPath(import.meta.url)), "..", "crates", "contracts", "golden");
const Api = HttpApi.make("api").addHttpApi(DomainApi).addHttpApi(CliApi);
const ORG = "0190a3c2-5f1e-7c4b-9d2a-1b3c4d5e6f70";
const TODO = "0190a3c2-5f1e-7c4b-9d2a-1b3c4d5e6f71";
const USER = "0190a3c2-5f1e-7c4b-9d2a-1b3c4d5e6f72";
const INVITATION = "0190a3c2-5f1e-7c4b-9d2a-1b3c4d5e6f73";
const SUBSCRIPTION = "0190a3c2-5f1e-7c4b-9d2a-1b3c4d5e6f74";
const TOKEN = "0190a3c2-5f1e-7c4b-9d2a-1b3c4d5e6f75";
const T0 = DateTime.makeUnsafe("2024-01-02T03:04:05.006Z");
const T1 = DateTime.makeUnsafe("2024-06-30T23:59:59Z");
const T2 = DateTime.makeUnsafe(0);
const id = (value) => value;
const user = new UserContract.User({
  id: id(USER),
  email: "ada@example.com",
  address: { country: "GB", street: "1 Analytical Way", postalCode: "N1 9GU" },
  createdAt: T0,
  updatedAt: T1,
});
const organization = new OrganizationContract.Organization({
  id: id(ORG),
  name: "Acme",
  createdAt: T0,
  updatedAt: T1,
  deletedAt: null,
});
const todo = new TodosContract.Todo({
  id: id(TODO),
  title: "Write the Rust mirror",
  completed: false,
});
const cliTodo = new CliTodosContract.CliTodo({ id: id(TODO), title: "Ship", completed: true });
const subscription = new BillingContract.SubscriptionResponse({
  id: id(SUBSCRIPTION),
  organizationId: id(ORG),
  status: "active",
  currentPeriodEnd: T1,
});
const successes = {
  todos: [
    [TodosContract.Todo, todo],
    [
      Schema.Array(TodosContract.Todo),
      [todo, new TodosContract.Todo({ id: id(TODO), title: "Two", completed: true })],
    ],
    [Schema.Array(TodosContract.Todo), []],
  ],
  user: [
    [UserContract.User, user],
    [
      UserContract.User,
      new UserContract.User({ ...user, address: null, createdAt: T2, updatedAt: T2 }),
    ],
    [UserContract.CreateUserResponse, new UserContract.CreateUserResponse({ id: id(USER) })],
    [
      UserContract.PaginatedUsers,
      new UserContract.PaginatedUsers({ users: [user], page: 1, pageSize: 20, total: 41 }),
    ],
  ],
  organization: [
    [OrganizationContract.Organization, organization],
    [
      OrganizationContract.Organization,
      new OrganizationContract.Organization({ ...organization, deletedAt: T1 }),
    ],
    [
      Schema.Array(OrganizationContract.MyOrganization),
      [new OrganizationContract.MyOrganization({ ...organization, isAdmin: true })],
    ],
    [
      OrganizationContract.CreateOrganizationResponse,
      new OrganizationContract.CreateOrganizationResponse({ id: id(ORG) }),
    ],
    [
      OrganizationContract.InviteUserResponse,
      new OrganizationContract.InviteUserResponse({ invitationId: id(INVITATION) }),
    ],
    [
      OrganizationContract.OrganizationMembersResponse,
      new OrganizationContract.OrganizationMembersResponse({
        members: [
          new OrganizationContract.OrganizationMember({
            userId: id(USER),
            email: "ada@example.com",
            joinedAt: T0,
            isAdmin: false,
          }),
        ],
      }),
    ],
    [
      OrganizationContract.PendingInvitationsResponse,
      new OrganizationContract.PendingInvitationsResponse({
        invitations: [
          new OrganizationContract.PendingInvitation({
            invitationId: id(INVITATION),
            inviteeEmail: "b@example.com",
            status: "pending",
            expiresAt: T1,
            createdAt: T0,
          }),
          new OrganizationContract.PendingInvitation({
            invitationId: id(INVITATION),
            inviteeEmail: "c@example.com",
            status: "expired",
            expiresAt: T0,
            createdAt: T2,
          }),
        ],
      }),
    ],
  ],
  organization_admin: [
    [
      OrganizationContract.PaginatedOrganizations,
      new OrganizationContract.PaginatedOrganizations({
        organizations: [organization],
        page: 2,
        pageSize: 10,
        total: 11,
      }),
    ],
  ],
  invitations: [
    [
      OrganizationContract.AcceptInvitationResponse,
      new OrganizationContract.AcceptInvitationResponse({ organizationId: id(ORG) }),
    ],
  ],
  auth_session: [
    [
      AuthContract.CurrentUserResponse,
      new AuthContract.CurrentUserResponse({ userId: id(USER), isSuperAdmin: true }),
    ],
  ],
  auth_tokens: [
    [
      AuthContract.CreateApiTokenResponse,
      new AuthContract.CreateApiTokenResponse({
        id: id(TOKEN),
        token: "pat_abc123",
        prefix: "pat_abc",
        expiresAt: T1,
      }),
    ],
    [
      AuthContract.CreateApiTokenResponse,
      new AuthContract.CreateApiTokenResponse({
        id: id(TOKEN),
        token: "pat_abc123",
        prefix: "pat_abc",
        expiresAt: null,
      }),
    ],
    [
      Schema.Array(AuthContract.ApiTokenSummary),
      [
        new AuthContract.ApiTokenSummary({
          id: id(TOKEN),
          label: "CI",
          prefix: "pat_abc",
          expiresAt: null,
          createdAt: T0,
          lastUsedAt: T1,
        }),
        new AuthContract.ApiTokenSummary({
          id: id(TOKEN),
          label: "laptop",
          prefix: "pat_def",
          expiresAt: T1,
          createdAt: T2,
          lastUsedAt: T0,
        }),
      ],
    ],
  ],
  billing: [
    [BillingContract.SubscriptionResponse, subscription],
    [
      BillingContract.SubscriptionResponse,
      new BillingContract.SubscriptionResponse({
        ...subscription,
        status: "past_due",
        currentPeriodEnd: null,
      }),
    ],
  ],
  cli_auth: [
    [
      CliAuthContract.DeviceStartResponse,
      new CliAuthContract.DeviceStartResponse({
        device_code: "dc_secret",
        user_code: "ABCD-2345",
        verification_uri: "https://app.example.com/device",
        verification_uri_complete: "https://app.example.com/device?code=ABCD-2345",
        interval: 5,
        expires_in: 600,
      }),
    ],
    [
      CliAuthContract.DeviceTokenResponse,
      new CliAuthContract.DeviceTokenResponse({
        access_token: "pat_xyz",
        token_type: "Bearer",
        expires_at: T1,
      }),
    ],
    [
      CliAuthContract.DeviceTokenResponse,
      new CliAuthContract.DeviceTokenResponse({
        access_token: "pat_xyz",
        token_type: "Bearer",
        expires_at: null,
      }),
    ],
  ],
  cli_organization: [
    [
      Schema.Array(CliOrganizationContract.CliOrganization),
      [new CliOrganizationContract.CliOrganization({ id: id(ORG), name: "Acme", isAdmin: false })],
    ],
  ],
  cli_todos: [
    [CliTodosContract.CliTodo, cliTodo],
    [Schema.Array(CliTodosContract.CliTodo), [cliTodo]],
  ],
};
const contractErrors = [
  [
    TodosContract.TodoNotFoundError,
    new TodosContract.TodoNotFoundError({ message: "Todo not found" }),
  ],
  [
    UserContract.UserAlreadyExistsError,
    new UserContract.UserAlreadyExistsError({
      email: "ada@example.com",
      message: "User already exists",
    }),
  ],
  [
    UserContract.UserNotFoundError,
    new UserContract.UserNotFoundError({ userId: id(USER), message: "User not found" }),
  ],
  [
    OrganizationContract.OrganizationNotFoundError,
    new OrganizationContract.OrganizationNotFoundError({
      organizationId: id(ORG),
      message: "Organization not found",
    }),
  ],
  [
    OrganizationContract.OrganizationNotDeletedError,
    new OrganizationContract.OrganizationNotDeletedError({
      organizationId: id(ORG),
      message: "Organization is not deleted",
    }),
  ],
  [
    OrganizationContract.InvitationNotFoundError,
    new OrganizationContract.InvitationNotFoundError({ message: "Invitation not found" }),
  ],
  [
    OrganizationContract.InvitationGoneError,
    new OrganizationContract.InvitationGoneError({
      reason: "accepted",
      message: "Invitation already accepted",
    }),
  ],
  [
    OrganizationContract.InvitationGoneError,
    new OrganizationContract.InvitationGoneError({
      reason: "revoked",
      message: "Invitation revoked",
    }),
  ],
  [
    OrganizationContract.InvitationGoneError,
    new OrganizationContract.InvitationGoneError({
      reason: "expired",
      message: "Invitation expired",
    }),
  ],
  [
    OrganizationContract.MembershipNotFoundError,
    new OrganizationContract.MembershipNotFoundError({ message: "Membership not found" }),
  ],
  [
    OrganizationContract.OrganizationRoleConflictError,
    new OrganizationContract.OrganizationRoleConflictError({
      reason: "already_admin",
      message: "Already an admin",
    }),
  ],
  [
    OrganizationContract.OrganizationRoleConflictError,
    new OrganizationContract.OrganizationRoleConflictError({
      reason: "not_admin",
      message: "Not an admin",
    }),
  ],
  [
    OrganizationContract.SuperAdminCannotOwnOrganizationError,
    new OrganizationContract.SuperAdminCannotOwnOrganizationError({
      message: "Super admins cannot own organizations",
    }),
  ],
  [
    BillingContract.SubscriptionNotFoundError,
    new BillingContract.SubscriptionNotFoundError({
      organizationId: id(ORG),
      message: "No subscription",
    }),
  ],
  [
    BillingContract.SubscriptionAlreadyExistsError,
    new BillingContract.SubscriptionAlreadyExistsError({
      organizationId: id(ORG),
      message: "Already subscribed",
    }),
  ],
  [
    CliAuthContract.DeviceAuthorizationPending,
    new CliAuthContract.DeviceAuthorizationPending({ message: "authorization_pending" }),
  ],
  [
    CliAuthContract.DeviceTokenExpired,
    new CliAuthContract.DeviceTokenExpired({ message: "expired_token" }),
  ],
  [
    CliAuthContract.DeviceCodeNotFound,
    new CliAuthContract.DeviceCodeNotFound({ message: "invalid_grant" }),
  ],
  [
    CliTodosContract.CliTodoNotFoundError,
    new CliTodosContract.CliTodoNotFoundError({ message: "Todo not found" }),
  ],
];
const genericErrors = Object.values(CustomHttpApiError).flatMap((ErrorClass) => {
  const Ctor = ErrorClass;
  return [
    [ErrorClass, new Ctor({})],
    [ErrorClass, new Ctor({ message: "with a message" })],
  ];
});
const inputs = {
  CreateTodoPayload: [
    { title: "Buy milk" },
    { title: "  padded  " },
    { title: "	\n\xA0\uFEFFunicode-trimmed\u2028\u3000" },
    { title: "\x85" },
    { title: "" },
    { title: "   " },
    { title: "\uFEFF\u2029" },
    { title: 1 },
    { title: null },
    {},
    { title: "extra keys are ignored", completed: true },
    [],
    null,
  ].map((input) => ({ name: "CreateTodoPayload", schema: TodosContract.CreateTodoPayload, input })),
  UpdateTodoPayload: [
    { title: " t ", completed: true },
    { title: "t", completed: "true" },
    { title: "t" },
    { title: " ", completed: false },
  ].map((input) => ({ name: "UpdateTodoPayload", schema: TodosContract.UpdateTodoPayload, input })),
  CliCreateTodoPayload: [{ title: " x " }, { title: "" }, { title: "\u3000" }].map((input) => ({
    name: "CliCreateTodoPayload",
    schema: CliTodosContract.CliCreateTodoPayload,
    input,
  })),
  CreateUserPayload: [
    { email: "a@b", country: "GB", street: "ab", postalCode: "ab" },
    { email: "ab", country: "GB", street: "ab", postalCode: "ab" },
    {
      email: "a".repeat(255),
      country: "G".repeat(50),
      street: "s".repeat(50),
      postalCode: "p".repeat(10),
    },
    { email: "a".repeat(256), country: "GB", street: "ab", postalCode: "ab" },
    { email: "a@b", country: "G", street: "ab", postalCode: "ab" },
    { email: "a@b", country: "GB", street: "ab", postalCode: "p".repeat(11) },
    { email: "\u{1F600}\u{1F600}", country: "GB", street: "ab", postalCode: "ab" },
    { email: "\u{1F600}", country: "GB", street: "ab", postalCode: "ab" },
    { email: "  a  ", country: "GB", street: "ab", postalCode: "ab" },
    { email: "a@b", country: "GB", street: "ab" },
  ].map((input) => ({ name: "CreateUserPayload", schema: UserContract.CreateUserPayload, input })),
  CreateOrganizationPayload: [
    { name: "A" },
    { name: "" },
    { name: "n".repeat(255) },
    { name: "n".repeat(256) },
    { name: " " },
  ].map((input) => ({
    name: "CreateOrganizationPayload",
    schema: OrganizationContract.CreateOrganizationPayload,
    input,
  })),
  InviteUserPayload: [
    { email: "a@b" },
    { email: "ab" },
    { email: "e".repeat(320) },
    { email: "e".repeat(321) },
  ].map((input) => ({
    name: "InviteUserPayload",
    schema: OrganizationContract.InviteUserPayload,
    input,
  })),
  CreateApiTokenPayload: [
    { label: "CI" },
    { label: "CI", expiresInDays: 1 },
    { label: "CI", expiresInDays: 3650 },
    { label: "CI", expiresInDays: 0 },
    { label: "CI", expiresInDays: 3651 },
    { label: "CI", expiresInDays: 30 },
    { label: "CI", expiresInDays: 1e3 },
    { label: "CI", expiresInDays: 1.5 },
    { label: "CI", expiresInDays: "30" },
    { label: "CI", expiresInDays: null },
    { label: "" },
    { label: "l".repeat(255) },
    { label: "l".repeat(256) },
    { label: "\u{1F600}".repeat(127) + "l" },
    { label: "\u{1F600}".repeat(128) },
  ].map((input) => ({
    name: "CreateApiTokenPayload",
    schema: AuthContract.CreateApiTokenPayload,
    input,
  })),
  DeviceApprovalPayload: [
    { userCode: "ABCD-2345" },
    { userCode: "" },
    { userCode: "c".repeat(32) },
    { userCode: "c".repeat(33) },
  ].map((input) => ({
    name: "DeviceApprovalPayload",
    schema: AuthContract.DeviceApprovalPayload,
    input,
  })),
  DeviceTokenPayload: [{ device_code: "dc" }, { device_code: "" }, { deviceCode: "dc" }].map(
    (input) => ({
      name: "DeviceTokenPayload",
      schema: CliAuthContract.DeviceTokenPayload,
      input,
    }),
  ),
  StartSubscriptionPayload: [{}, { priceId: "ignored" }, null, []].map((input) => ({
    name: "StartSubscriptionPayload",
    schema: BillingContract.StartSubscriptionPayload,
    input,
  })),
  FindUsersParams: [
    ...[
      "1",
      "01",
      "1.0",
      "1e1",
      " 2",
      "2 ",
      "",
      "0",
      "-1",
      "0x10",
      "0X1f",
      "0b11",
      "0o17",
      "-0x10",
      "Infinity",
      "-Infinity",
      "NaN",
      "+3",
      "1_0",
      ".5e1",
      "5.",
      ".",
      "1e",
      "abc",
      "1.5",
      "\xA07\uFEFF",
      "1e400",
      "9007199254740993",
    ].map((page) => ({ page, pageSize: "10" })),
    ...["1", "100", "101", "0"].map((pageSize) => ({ page: "1", pageSize })),
    { page: "1" },
    { page: ["1", "2"], pageSize: "10" },
    { page: "1", pageSize: "10", extra: "ignored" },
  ].map((input) => ({
    name: "FindUsersParams",
    schema: Schema.toCodecArrayFromSingle(UserContract.FindUsersParams),
    input,
  })),
  FindAllOrganizationsParams: [
    { page: "1", pageSize: "10" },
    { page: "1", pageSize: "10", includeDeleted: "true" },
    { page: "1", pageSize: "10", includeDeleted: "false" },
    { page: "1", pageSize: "10", includeDeleted: "TRUE" },
    { page: "1", pageSize: "10", includeDeleted: "" },
    { page: "1", pageSize: "10", includeDeleted: ["true", "false"] },
  ].map((input) => ({
    name: "FindAllOrganizationsParams",
    schema: Schema.toCodecArrayFromSingle(OrganizationContract.FindAllOrganizationsParams),
    input,
  })),
  CallbackParams: [
    {},
    { code: "c", state: "s" },
    { error: "access_denied", error_description: "nope", extra: "x" },
    { code: ["a", "b"] },
    { code: "" },
  ].map((input) => ({
    name: "CallbackParams",
    schema: Schema.toCodecArrayFromSingle(AuthContract.CallbackParams),
    input,
  })),
};
const encodeJson = (schema, value) =>
  JSON.stringify(Schema.encodeUnknownSync(Schema.toCodecJson(schema))(value));
const decodeJson = (schema, input) => {
  const codec = Schema.toCodecJson(schema);
  try {
    const decoded = Schema.decodeUnknownSync(codec)(input);
    return { ok: true, decoded: JSON.stringify(Schema.encodeUnknownSync(codec)(decoded)) };
  } catch (error) {
    return { ok: false, issue: String(error.message) };
  }
};
const unwrap = (schema) => schema.schema ?? schema;
const errorTag = (schema) => {
  const fields = unwrap(schema).fields;
  return fields._tag.ast.literal;
};
const errorFixtures = (samples) =>
  samples.map(([schema, value]) => ({
    tag: errorTag(schema),
    status: HttpApiSchema.getStatusErrorSchema(schema),
    wire: encodeJson(schema, value),
  }));
const cliGroups = new Set(Object.keys(CliApi.groups));
const endpoints = Object.values(Api.groups).flatMap((group) =>
  Object.values(group.endpoints).map((endpoint) => ({
    api: cliGroups.has(group.identifier) ? "cli" : "domain",
    group: group.identifier,
    name: endpoint.identifier,
    method: endpoint.method,
    path: endpoint.path,
    auth: endpoint.middlewares.has(UserAuthMiddleware),
    payload: endpoint.payload.size > 0,
    success: [...endpoint.success].map((schema) => ({
      status: HttpApiSchema.getStatusSuccessSchema(schema),
      body: unwrap(schema).ast._tag !== "Void",
    })),
    errors: [...endpoint.error].map((schema) => ({
      tag: errorTag(schema),
      status: HttpApiSchema.getStatusErrorSchema(schema),
    })),
  })),
);
const sampleSuccess = {
  "todos.get": [todo],
  "todos.create": todo,
  "todos.update": todo,
  "user.find": new UserContract.PaginatedUsers({ users: [user], page: 1, pageSize: 20, total: 1 }),
  "user.create": new UserContract.CreateUserResponse({ id: id(USER) }),
  "organizationAdmin.findAll": new OrganizationContract.PaginatedOrganizations({
    organizations: [organization],
    page: 1,
    pageSize: 10,
    total: 1,
  }),
  "authTokens.create": new AuthContract.CreateApiTokenResponse({
    id: id(TOKEN),
    token: "pat_abc",
    prefix: "pat_a",
    expiresAt: null,
  }),
  "billing.startSubscription": subscription,
  "cliAuth.deviceStart": new CliAuthContract.DeviceStartResponse({
    device_code: "dc",
    user_code: "ABCD-2345",
    verification_uri: "https://app.example.com/device",
    verification_uri_complete: "https://app.example.com/device?code=ABCD-2345",
    interval: 5,
    expires_in: 600,
  }),
};
class UndeclaredError extends Schema.TaggedError()("UndeclaredError", {
  message: Schema.String,
}) {}
const echoed = {
  "todos.create": ({ payload }) =>
    new TodosContract.Todo({ id: id(TODO), title: String(payload?.title), completed: false }),
  "invitations.accept": ({ params }) =>
    new OrganizationContract.AcceptInvitationResponse({
      organizationId: id(String(params?.token)),
    }),
  "user.find": ({ query }) =>
    new UserContract.PaginatedUsers({
      users: [],
      page: Number(query?.page),
      pageSize: Number(query?.pageSize),
      total: 0,
    }),
  "organizationAdmin.findAll": ({ query }) =>
    new OrganizationContract.PaginatedOrganizations({
      organizations: [
        new OrganizationContract.Organization({
          ...organization,
          name: `includeDeleted=${String(query?.includeDeleted)}`,
        }),
      ],
      page: Number(query?.page),
      pageSize: Number(query?.pageSize),
      total: 1,
    }),
};
const probeHandler = (groupId, endpoint) => (decoded) =>
  Effect.gen(function* () {
    const request = yield* HttpServerRequest.HttpServerRequest;
    const probe = request.headers["x-probe"] ?? "ok";
    if (probe === "defect") return yield* Effect.die(new Error("boom"));
    if (probe === "undeclared")
      return yield* new UndeclaredError({ message: "not in the contract" });
    if (probe.startsWith("fail:")) {
      const [tag, message] = probe.slice("fail:".length).split("|");
      const schema = [...endpoint.error].find((candidate) => errorTag(candidate) === tag);
      const Ctor = unwrap(schema);
      return yield* Effect.fail(
        new Ctor(message === void 0 ? {} : { message, organizationId: ORG, reason: "expired" }),
      );
    }
    const key = `${groupId}.${endpoint.identifier}`;
    return echoed[key]?.(decoded) ?? sampleSuccess[key];
  });
const groupLayers = Object.values(Api.groups).map((group) =>
  HttpApiBuilder.group(Api, group.identifier, (handlers) =>
    Object.values(group.endpoints).reduce(
      (built, endpoint) =>
        built.handle(endpoint.identifier, probeHandler(group.identifier, endpoint)),
      handlers,
    ),
  ),
);
const AuthLive = Layer.succeed(UserAuthMiddleware, (httpEffect) =>
  Effect.gen(function* () {
    const request = yield* HttpServerRequest.HttpServerRequest;
    const authorization = request.headers.authorization;
    if (authorization === "Bearer down") {
      return yield* new CustomHttpApiError.ServiceUnavailable({
        message: "Auth store is unavailable",
      });
    }
    if (authorization !== "Bearer ok") return yield* new CustomHttpApiError.Unauthorized();
    return yield* Effect.provideService(httpEffect, CurrentUser, {
      sessionId: "s",
      userId: id(USER),
    });
  }),
);
const { handler, dispose } = HttpRouter.toWebHandler(
  HttpApiBuilder.layer(Api).pipe(
    Layer.provide(Layer.mergeAll(...groupLayers)),
    Layer.provide(AuthLive),
    Layer.provide(HttpServer.layerServices),
  ),
  { disableLogger: true },
);
const authed = { authorization: "Bearer ok" };
const json = { ...authed, "content-type": "application/json" };
const probes = [
  { name: "success array", method: "GET", path: `/orgs/${ORG}/todos`, headers: authed },
  {
    name: "success object",
    method: "POST",
    path: `/orgs/${ORG}/todos`,
    headers: json,
    body: '{"title":"x"}',
  },
  { name: "success void", method: "DELETE", path: `/orgs/${ORG}/todos/${TODO}`, headers: authed },
  {
    name: "success void on a public post",
    method: "POST",
    path: "/webhooks/stripe",
    body: "raw bytes",
  },
  {
    name: "success with no payload declared and no body",
    method: "POST",
    path: "/cli/device/start",
  },
  { name: "no credential", method: "GET", path: `/orgs/${ORG}/todos` },
  {
    name: "auth store down",
    method: "GET",
    path: `/orgs/${ORG}/todos`,
    headers: { authorization: "Bearer down" },
  },
  {
    name: "auth runs before payload decoding",
    method: "POST",
    path: `/orgs/${ORG}/todos`,
    headers: { "content-type": "application/json" },
    body: "{",
  },
  { name: "auth runs before params decoding", method: "GET", path: "/users?page=0&pageSize=10" },
  {
    name: "declared contract error",
    method: "PUT",
    path: `/orgs/${ORG}/todos/${TODO}`,
    headers: { ...json, "x-probe": "fail:TodoNotFoundError|Todo not found" },
    body: '{"title":"t","completed":true}',
  },
  {
    name: "declared generic error without message",
    method: "POST",
    path: "/auth/device/approve",
    headers: { ...json, "x-probe": "fail:NotFound" },
    body: '{"userCode":"ABCD"}',
  },
  {
    name: "declared generic error with message",
    method: "GET",
    path: `/orgs/${ORG}/todos`,
    headers: { ...authed, "x-probe": "fail:Forbidden|Not a member" },
  },
  {
    name: "declared error with extra fields",
    method: "DELETE",
    path: `/orgs/${ORG}`,
    headers: { ...authed, "x-probe": "fail:OrganizationNotFoundError|Organization not found" },
  },
  {
    name: "defect",
    method: "GET",
    path: `/orgs/${ORG}/todos`,
    headers: { ...authed, "x-probe": "defect" },
  },
  {
    name: "undeclared typed failure",
    method: "GET",
    path: `/orgs/${ORG}/todos`,
    headers: { ...authed, "x-probe": "undeclared" },
  },
  {
    name: "payload fails its schema",
    method: "POST",
    path: `/orgs/${ORG}/todos`,
    headers: json,
    body: '{"title":"   "}',
  },
  {
    name: "payload is not json",
    method: "POST",
    path: `/orgs/${ORG}/todos`,
    headers: json,
    body: "{",
  },
  { name: "payload is empty", method: "POST", path: `/orgs/${ORG}/todos`, headers: json, body: "" },
  {
    name: "payload without content-type",
    method: "POST",
    path: `/orgs/${ORG}/todos`,
    headers: authed,
    body: '{"title":"x"}',
    untypedBody: true,
  },
  {
    name: "payload is trimmed before it is checked",
    method: "POST",
    path: `/orgs/${ORG}/todos`,
    headers: json,
    body: '{"title":"  padded\\u3000"}',
  },
  {
    name: "payload type mismatch",
    method: "POST",
    path: `/orgs/${ORG}/todos`,
    headers: json,
    body: '{"title":1}',
  },
  {
    name: "payload is a json array",
    method: "POST",
    path: `/orgs/${ORG}/todos`,
    headers: json,
    body: "[]",
  },
  {
    name: "payload is json null",
    method: "POST",
    path: `/orgs/${ORG}/todos`,
    headers: json,
    body: "null",
  },
  {
    name: "optional payload key sent as null",
    method: "POST",
    path: "/auth/tokens",
    headers: json,
    body: '{"label":"CI","expiresInDays":null}',
  },
  {
    name: "integral float accepted as an int",
    method: "POST",
    path: "/auth/tokens",
    headers: json,
    body: '{"label":"CI","expiresInDays":30.0}',
  },
  {
    name: "payload on a payload-less endpoint is ignored",
    method: "POST",
    path: "/cli/device/start",
    headers: { "content-type": "application/json" },
    body: "{",
  },
  {
    name: "percent-encoded path param",
    method: "POST",
    path: "/invitations/a%20b%2Fc/accept",
    headers: authed,
  },
  {
    name: "path param with a plus",
    method: "POST",
    path: "/invitations/a+b/accept",
    headers: authed,
  },
  { name: "query echo", method: "GET", path: "/users?page=%2B3&pageSize=0x0a", headers: authed },
  { name: "query empty value", method: "GET", path: "/users?page=&pageSize=10", headers: authed },
  {
    name: "query plus as space",
    method: "GET",
    path: "/users?page=+4+&pageSize=10",
    headers: authed,
  },
  {
    name: "query flag absent",
    method: "GET",
    path: "/admin/orgs?page=1&pageSize=10",
    headers: authed,
  },
  {
    name: "query flag false",
    method: "GET",
    path: "/admin/orgs?page=1&pageSize=10&includeDeleted=false",
    headers: authed,
  },
  {
    name: "query flag empty",
    method: "GET",
    path: "/admin/orgs?page=1&pageSize=10&includeDeleted=",
    headers: authed,
  },
  {
    name: "query key without a value",
    method: "GET",
    path: "/admin/orgs?page=1&pageSize=10&includeDeleted",
    headers: authed,
  },
  {
    name: "payload with a charset content-type",
    method: "POST",
    path: `/orgs/${ORG}/todos`,
    headers: { ...authed, "content-type": "application/json; charset=utf-8" },
    body: '{"title":"x"}',
  },
  {
    name: "payload with an unsupported content-type",
    method: "POST",
    path: `/orgs/${ORG}/todos`,
    headers: { ...authed, "content-type": "text/plain" },
    body: '{"title":"x"}',
  },
  {
    name: "payload with extra keys",
    method: "POST",
    path: `/orgs/${ORG}/todos`,
    headers: json,
    body: '{"title":"x","completed":true,"id":"y"}',
  },
  {
    name: "empty-struct payload with no body",
    method: "POST",
    path: `/orgs/${ORG}/billing/subscriptions`,
    headers: json,
    body: "",
  },
  {
    name: "empty-struct payload with {}",
    method: "POST",
    path: `/orgs/${ORG}/billing/subscriptions`,
    headers: json,
    body: "{}",
  },
  {
    name: "query fails its schema",
    method: "GET",
    path: "/users?page=0&pageSize=10",
    headers: authed,
  },
  { name: "query missing a key", method: "GET", path: "/users?page=1", headers: authed },
  {
    name: "query repeated key",
    method: "GET",
    path: "/users?page=1&page=2&pageSize=10",
    headers: authed,
  },
  {
    name: "query number formats",
    method: "GET",
    path: "/users?page=0x1&pageSize=%201e1%20",
    headers: authed,
  },
  {
    name: "query literal flag rejected",
    method: "GET",
    path: "/admin/orgs?page=1&pageSize=10&includeDeleted=yes",
    headers: authed,
  },
  {
    name: "query literal flag accepted",
    method: "GET",
    path: "/admin/orgs?page=1&pageSize=10&includeDeleted=true",
    headers: authed,
  },
  {
    name: "query on an endpoint without one",
    method: "GET",
    path: `/orgs/${ORG}/todos?anything=1`,
    headers: authed,
  },
  {
    name: "path param is not a uuid",
    method: "GET",
    path: "/orgs/not-a-uuid/todos",
    headers: authed,
  },
  {
    name: "trailing slash on a prefixed root",
    method: "GET",
    path: "/users/?page=1&pageSize=10",
    headers: authed,
  },
  {
    name: "prefixed root without a slash",
    method: "GET",
    path: "/users?page=1&pageSize=10",
    headers: authed,
  },
  { name: "unknown route", method: "GET", path: "/nope" },
  {
    name: "known path, unknown method",
    method: "PATCH",
    path: `/orgs/${ORG}/todos`,
    headers: authed,
  },
  { name: "head on a get route", method: "HEAD", path: `/orgs/${ORG}/todos`, headers: authed },
];
const runProbe = async (probe) => {
  const response = await handler(
    new Request(`http://in-memory.test${probe.path}`, {
      method: probe.method,
      headers: probe.headers,
      body: probe.untypedBody ? new TextEncoder().encode(probe.body) : probe.body,
    }),
  );
  return {
    ...probe,
    status: response.status,
    contentType: response.headers.get("content-type"),
    body: await response.text(),
  };
};
const prettierConfig = await prettier.resolveConfig(join(here, "fixtures", "x.json"));
const write = async (relative, value) => {
  const path = join(here, relative);
  mkdirSync(dirname(path), { recursive: true });
  const formatted = await prettier.format(JSON.stringify(value), {
    ...prettierConfig,
    filepath: path,
  });
  writeFileSync(path, formatted);
};
for (const [contract, samples] of Object.entries(successes)) {
  await write(
    `fixtures/success/${contract}.json`,
    samples.map(([schema, value]) => encodeJson(schema, value)),
  );
}
await write("fixtures/errors/contract.json", errorFixtures(contractErrors));
await write("fixtures/errors/generic.json", errorFixtures(genericErrors));
for (const [name, cases] of Object.entries(inputs)) {
  await write(
    `fixtures/inputs/${name}.json`,
    cases.map(({ schema, input }) => ({ input, ...decodeJson(schema, input) })),
  );
}
await write("fixtures/endpoints.json", endpoints);
await write("fixtures/wire.json", await Promise.all(probes.map(runProbe)));
await write("openapi.json", OpenApi.fromApi(Api));
await dispose();
