use authz::ResolveError;
use kernel::ddd::OrganizationId;
use kernel::ports::AppAuthz;
use pretty_assertions::assert_eq;
use uuid::Uuid;

use super::policies_test::organization_queries;
use super::resource_resolver::organization_resolver;
use crate::queries::find_organization_by_id::query::OrganizationByIdView;

const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));

#[tokio::test]
async fn resolves_a_known_organization_to_its_read_model_view() {
    let resolver = organization_resolver(organization_queries());

    assert_eq!(
        resolver.resolve(&ORG).await.ok(),
        Some(OrganizationByIdView {
            organization_id: ORG
        })
    );
}

#[tokio::test]
async fn an_unknown_organization_resolves_to_missing() {
    let resolver = organization_resolver(organization_queries());
    let unknown = OrganizationId::new(Uuid::nil());

    assert!(matches!(
        resolver.resolve(&unknown).await,
        Err(ResolveError::<AppAuthz>::Missing(_))
    ));
}
