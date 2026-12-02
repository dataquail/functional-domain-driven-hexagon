use authz::AuthzError;
use kernel::ddd::OrganizationId;
use kernel::ports::{Forbidden, ResourceNotFound};
use platform_infra::http::HttpFailure;
use pretty_assertions::assert_eq;
use uuid::Uuid;

use super::organization_failure_util::{organization_authz_failure, organization_not_found};

const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));

fn declared(failure: HttpFailure) -> Option<(u16, &'static str, String)> {
    match failure {
        HttpFailure::Declared {
            status, tag, body, ..
        } => Some((status, tag, body)),
        _ => None,
    }
}

#[test]
fn names_the_organization_in_its_404() {
    let (status, tag, body) = declared(organization_not_found(ORG)).unwrap();

    assert_eq!((status, tag), (404, "OrganizationNotFoundError"));
    assert!(body.contains("Organization 11111111-1111-1111-1111-111111111111 not found"));
}

#[test]
fn a_missing_resource_becomes_the_organization_404() {
    let failure =
        organization_authz_failure(ORG)(AuthzError::ResourceMissing(ResourceNotFound::new("")));

    assert_eq!(
        declared(failure).map(|(_, tag, _)| tag),
        Some("OrganizationNotFoundError")
    );
}

#[test]
fn a_refusal_stays_a_403() {
    let failure = organization_authz_failure(ORG)(AuthzError::Denied(Forbidden {
        message: "Not permitted: organization.update".to_owned(),
    }));

    assert_eq!(declared(failure).map(|(status, _, _)| status), Some(403));
}
