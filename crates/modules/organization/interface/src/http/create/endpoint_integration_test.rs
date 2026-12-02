use contracts::organization::{CreateOrganizationPayload, CreateOrganizationResponse};
use pretty_assertions::assert_eq;
use test_support::fakes::MEMBER_CALLER_ID;
use test_support::server::ServerSuite;

/// Super-admins can't own organizations, so creating one runs as a member.
const SUITE: ServerSuite = ServerSuite::new(&[
    "organization.memberships",
    "organization.organizations",
    "platform.roles",
    "user.users",
])
.as_member()
.seeding_callers();

#[tokio::test]
async fn creates_an_org_returns_its_id_and_seeds_the_caller_as_the_first_membership() {
    let server = SUITE.start().await;

    let created: CreateOrganizationResponse = server
        .client
        .endpoint("organization", "create")
        .payload(&CreateOrganizationPayload {
            name: "Acme".to_owned(),
        })
        .send()
        .await
        .unwrap();

    let id = created.id.into_uuid();
    let named = server
        .database
        .exec(
            r#"SELECT 1 FROM "organization".organizations WHERE id = $1 AND name = 'Acme'"#,
            &[&id],
        )
        .await
        .unwrap();
    assert_eq!(named, 1);
    let members = server
        .database
        .exec(
            r#"SELECT 1 FROM "organization".memberships WHERE organization_id = $1"#,
            &[&id],
        )
        .await
        .unwrap();
    let caller = server
        .database
        .exec(
            r#"SELECT 1 FROM "organization".memberships WHERE organization_id = $1 AND user_id = $2"#,
            &[&id, &MEMBER_CALLER_ID.into_uuid()],
        )
        .await
        .unwrap();
    assert_eq!((members, caller), (1, 1));
}
