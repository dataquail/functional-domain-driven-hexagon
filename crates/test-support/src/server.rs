//! `describeServer`: the application assembled exactly as `app` assembles it, over the test
//! database, served in memory to a typed client.

use std::sync::Arc;

use app::{
    Application, ApplicationAdapters, ApplicationEnvironment, Authentication, build_application,
};
use billing_module::platform::BillingGatewayFake;
use cqrs::{CommandBus, QueryBus};
use database::Database;
use kernel::ports::MailMessage;
use platform_infra::config::Config;
use platform_infra::testing::{
    FakeAuthenticator, FixedClock, MEMBER_CALLER_ID, MailerFake, SUPER_ADMIN_CALLER_ID,
};

use time::{Duration, OffsetDateTime};

use crate::client::ApiClient;
use crate::fakes::UnreachableIssuer;
use crate::integration::integration_database;

/// Who every request is authenticated as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestCaller {
    SuperAdmin,
    Member,
}

/// One endpoint test file's setup: the tables emptied before each test, the caller, and whether
/// both callers (and the super-admin's role) are seeded.
#[derive(Debug, Clone, Copy)]
pub struct ServerSuite {
    tables: &'static [&'static str],
    caller: TestCaller,
    seed_callers: bool,
    live_authentication: bool,
    fixed_clock: bool,
}

impl ServerSuite {
    /// The super-admin caller, nothing seeded.
    pub const fn new(tables: &'static [&'static str]) -> Self {
        Self {
            tables,
            caller: TestCaller::SuperAdmin,
            seed_callers: false,
            live_authentication: false,
            fixed_clock: false,
        }
    }

    /// Every request as the member caller, for the 403 paths of super-admin-only endpoints.
    pub const fn as_member(self) -> Self {
        Self {
            caller: TestCaller::Member,
            ..self
        }
    }

    /// Seeds both callers' `"user".users` rows and the super-admin's `super_admin` role, for
    /// tests that reach authorization or a table that references a user.
    pub const fn seeding_callers(self) -> Self {
        Self {
            seed_callers: true,
            ..self
        }
    }

    /// The production authenticator (bearer token, then session cookie) instead of a fixed
    /// caller, for the tests of authentication itself. The config is `Config::for_tests`.
    pub const fn with_live_authentication(self) -> Self {
        Self {
            live_authentication: true,
            ..self
        }
    }

    /// A clock that stands still at [`FIXED_CLOCK_START`] until the test moves it, for the
    /// throttles and TTLs measured against the clock.
    pub const fn with_fixed_clock(self) -> Self {
        Self {
            fixed_clock: true,
            ..self
        }
    }

    /// A server over freshly emptied tables. It is built per test: a pool is bound to the runtime
    /// of the `#[tokio::test]` that opened it, and assembly itself is in-memory and cheap.
    #[expect(
        clippy::panic,
        reason = "a server that cannot assemble is a broken test, not a result"
    )]
    pub async fn start(&self) -> TestServer {
        let database = integration_database(self.tables).await;
        if self.seed_callers {
            seed_callers(&database).await;
        }
        let authentication = match (self.live_authentication, self.caller) {
            (true, _) => Authentication::Live,
            (false, TestCaller::SuperAdmin) => {
                Authentication::Fixed(Arc::new(FakeAuthenticator::super_admin()))
            }
            (false, TestCaller::Member) => {
                Authentication::Fixed(Arc::new(FakeAuthenticator::member()))
            }
        };
        let mut environment = ApplicationEnvironment::new(
            database.clone(),
            Config::for_tests(),
            authentication,
            ApplicationAdapters {
                issuer_transport: Arc::new(UnreachableIssuer),
                billing_gateway: Arc::new(BillingGatewayFake::new()),
            },
        );
        let mailer = Arc::new(MailerFake::new());
        environment.mailer = Arc::clone(&mailer) as Arc<dyn kernel::ports::Mailer>;
        let clock = self.fixed_clock.then(|| {
            let clock = Arc::new(FixedClock::at(FIXED_CLOCK_START));
            environment.clock = Arc::clone(&clock) as Arc<dyn kernel::ports::Clock>;
            clock
        });
        let application = match build_application(environment) {
            Ok(application) => application,
            Err(error) => panic!("the test application does not assemble: {error}"),
        };
        TestServer {
            client: ApiClient::new(application.router.clone()),
            database,
            application,
            clock,
            mailer,
        }
    }
}

/// Where a suite `with_fixed_clock` starts: 2025-01-01T00:00:00Z.
pub const FIXED_CLOCK_START: OffsetDateTime =
    match OffsetDateTime::from_unix_timestamp(1_735_689_600) {
        Ok(start) => start,
        Err(_) => OffsetDateTime::UNIX_EPOCH,
    };

pub struct TestServer {
    pub client: ApiClient,
    pub database: Database,
    pub application: Application,
    clock: Option<Arc<FixedClock>>,
    mailer: Arc<MailerFake>,
}

impl TestServer {
    /// The app-wide command bus, for seeding through production paths.
    pub fn command_bus(&self) -> &CommandBus {
        &self.application.command_bus
    }

    /// The app-wide query bus, for reading back through production paths.
    pub fn query_bus(&self) -> &QueryBus {
        &self.application.query_bus
    }

    /// Every message the application handed to its mail transport.
    pub fn sent_mail(&self) -> Vec<MailMessage> {
        self.mailer.sent()
    }

    /// Moves the suite's fixed clock forward.
    #[expect(
        clippy::panic,
        reason = "moving a clock the suite did not fix is a broken test, not a result"
    )]
    pub fn advance_clock(&self, seconds: i64) {
        match &self.clock {
            Some(clock) => clock.advance(Duration::seconds(seconds)),
            None => panic!("advance_clock needs a suite built `with_fixed_clock`"),
        }
    }

    /// Waits for the background work requests scheduled (the sliding-TTL touches).
    pub async fn drain(&self) {
        self.application.execution_context.drain().await;
    }
}

#[expect(
    clippy::panic,
    reason = "a seed that cannot run is a broken test, not a result"
)]
async fn seed_callers(database: &Database) {
    let (super_admin, member) = (
        SUPER_ADMIN_CALLER_ID.into_uuid(),
        MEMBER_CALLER_ID.into_uuid(),
    );
    let users = database
        .exec(
            r#"INSERT INTO "user".users (id, email, country, street, postal_code, created_at, updated_at)
               VALUES ($1, 'super-admin@test.local', 'USA', '1 St', '00000', now(), now()),
                      ($2, 'member@test.local', 'USA', '2 St', '00000', now(), now())
               ON CONFLICT (id) DO NOTHING"#,
            &[&super_admin, &member],
        )
        .await;
    let role = database
        .exec(
            "INSERT INTO platform.roles (user_id, role) VALUES ($1, 'super_admin') \
             ON CONFLICT (user_id, role) DO NOTHING",
            &[&super_admin],
        )
        .await;
    if let Err(error) = users.and(role) {
        panic!("could not seed the test callers: {error}");
    }
}
