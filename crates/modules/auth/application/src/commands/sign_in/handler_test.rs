use auth_domain::auth_identity::errors::{IdentityEmailAlreadyRegistered, IdentityMissingEmail};
use auth_domain::auth_identity::root::AuthIdentityRoot;
use auth_domain::auth_identity::specification::by_subject;
use auth_domain::ports::repositories::auth_identity_repository::AuthIdentityRepository;
use auth_domain::ports::repositories::session_repository::SessionRepository;
use auth_domain::session::specification::with_id;
use auth_infrastructure::acl::user_provisioning::acl_fake::UserProvisioningFake;
use auth_infrastructure::repositories::auth_identity::repository_fake::AuthIdentityRepositoryFake;
use auth_infrastructure::repositories::session::repository_fake::SessionRepositoryFake;
use kernel::ddd::UserId;
use kernel::testing::{CryptoFake, FixedClock};
use pretty_assertions::assert_eq;
use unit_of_work::testing::PassThroughUnitOfWork;
use uuid::Uuid;

use super::command::{SignInCommand, SignInError, SignInResult};
use super::handler::{SignInDependencies, sign_in_handler};

const USER: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const PROVISIONED: UserId = UserId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const EXISTING: UserId = UserId::new(Uuid::from_u128(0x3333_3333_3333_3333_3333_3333_3333_3333));
const SUBJECT: &str = "identity-sub-1";

struct Harness {
    identities: AuthIdentityRepositoryFake,
    sessions: SessionRepositoryFake,
    provisioning: UserProvisioningFake,
    unit_of_work: PassThroughUnitOfWork,
}

impl Harness {
    fn new(provisioning: UserProvisioningFake) -> Self {
        Self {
            identities: AuthIdentityRepositoryFake::with_identities([AuthIdentityRoot {
                subject: SUBJECT.to_owned(),
                user_id: USER,
                provider: "better-auth".to_owned(),
            }]),
            sessions: SessionRepositoryFake::new(),
            provisioning,
            unit_of_work: PassThroughUnitOfWork::new(),
        }
    }

    async fn sign_in(
        &self,
        subject: &str,
        email: Option<&str>,
        email_verified: bool,
    ) -> Result<SignInResult, SignInError> {
        let (clock, crypto) = (FixedClock::new(), CryptoFake::new());
        sign_in_handler(
            SignInDependencies {
                identities: &self.identities,
                sessions: &self.sessions,
                provisioning: &self.provisioning,
                unit_of_work: &self.unit_of_work,
                clock: &clock,
                crypto: &crypto,
            },
            SignInCommand {
                subject: subject.to_owned(),
                email: email.map(str::to_owned),
                email_verified,
                ttl_seconds: 3600,
                absolute_ttl_seconds: 43200,
            },
        )
        .await
        .map_err(|failure| failure.into_expected().unwrap())
    }

    async fn linked(&self, subject: &str) -> Option<AuthIdentityRoot> {
        self.identities
            .find_one(&by_subject(subject))
            .await
            .unwrap()
    }
}

fn provisioning() -> UserProvisioningFake {
    UserProvisioningFake::new().provisioning(PROVISIONED)
}

#[tokio::test]
async fn creates_a_session_and_returns_the_new_session_id_for_a_known_subject() {
    let harness = Harness::new(provisioning());

    let result = harness
        .sign_in(SUBJECT, Some("admin@example.com"), true)
        .await
        .unwrap();

    assert_eq!(result.user_id, USER);
    let stored = harness
        .sessions
        .find_one(&with_id(result.session_id))
        .await
        .unwrap()
        .unwrap();
    assert_eq!((stored.user_id, stored.subject.as_str()), (USER, SUBJECT));
    assert_eq!(stored.revoked_at, None);
}

#[tokio::test]
async fn jit_provisions_a_user_and_links_the_identity_for_an_unknown_subject() {
    let harness = Harness::new(provisioning());

    let result = harness
        .sign_in("new-subject", Some("new@example.com"), true)
        .await
        .unwrap();

    assert_eq!(result.user_id, PROVISIONED);
    let linked = harness.linked("new-subject").await.unwrap();
    assert_eq!(
        (linked.user_id, linked.provider.as_str()),
        (PROVISIONED, "better-auth")
    );
    let stored = harness
        .sessions
        .find_one(&with_id(result.session_id))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.user_id, PROVISIONED);
}

#[tokio::test]
async fn fails_identity_missing_email_when_an_unknown_subject_has_no_email_to_provision_with() {
    let harness = Harness::new(provisioning());

    assert_eq!(
        harness.sign_in("no-email-subject", None, true).await,
        Err(SignInError::IdentityMissingEmail(IdentityMissingEmail {
            subject: "no-email-subject".to_owned()
        }))
    );
}

#[tokio::test]
async fn fails_identity_email_already_registered_when_provisioning_conflicts_on_a_registered_email()
{
    let harness = Harness::new(UserProvisioningFake::new().conflicting("taken@example.com"));

    assert_eq!(
        harness
            .sign_in("dup-subject", Some("taken@example.com"), true)
            .await,
        Err(SignInError::IdentityEmailAlreadyRegistered(
            IdentityEmailAlreadyRegistered {
                email: "taken@example.com".to_owned()
            }
        ))
    );
}

#[tokio::test]
async fn links_a_new_identity_to_the_user_already_registered_under_its_verified_email() {
    let harness =
        Harness::new(UserProvisioningFake::new().existing("member@example.com", EXISTING));

    let result = harness
        .sign_in("second-identity", Some("member@example.com"), true)
        .await
        .unwrap();

    assert_eq!(result.user_id, EXISTING);
    let linked = harness.linked("second-identity").await.unwrap();
    assert_eq!(
        (linked.user_id, linked.provider.as_str()),
        (EXISTING, "better-auth")
    );
}

#[tokio::test]
async fn refuses_to_link_on_an_unverified_email_so_whoever_claims_an_address_cannot_take_its_account()
 {
    let harness =
        Harness::new(UserProvisioningFake::new().existing("member@example.com", EXISTING));

    assert_eq!(
        harness
            .sign_in("unverified-identity", Some("member@example.com"), false)
            .await,
        Err(SignInError::IdentityEmailAlreadyRegistered(
            IdentityEmailAlreadyRegistered {
                email: "member@example.com".to_owned()
            }
        ))
    );
    assert_eq!(harness.linked("unverified-identity").await, None);
}
