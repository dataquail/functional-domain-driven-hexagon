use contracts::user::UserNotFoundError;
use pretty_assertions::assert_eq;

use crate::client::ErrorResponse;

#[test]
fn decodes_an_error_whose_status_and_tag_match() {
    let response = ErrorResponse {
        status: 404,
        body: r#"{"_tag":"UserNotFoundError","userId":"00000000-0000-0000-0000-000000000000","message":"gone"}"#
            .to_owned(),
    };

    assert_eq!(
        response
            .decode::<UserNotFoundError>()
            .map(|error| error.message),
        Some("gone".to_owned())
    );
}

#[test]
fn refuses_an_error_with_another_status_or_tag() {
    let wrong_status = ErrorResponse {
        status: 409,
        body: r#"{"_tag":"UserNotFoundError","userId":"00000000-0000-0000-0000-000000000000","message":""}"#
            .to_owned(),
    };
    let wrong_tag = ErrorResponse {
        status: 404,
        body: r#"{"_tag":"NotFound","message":""}"#.to_owned(),
    };

    assert_eq!(wrong_status.decode::<UserNotFoundError>(), None);
    assert_eq!(wrong_tag.decode::<UserNotFoundError>(), None);
}
