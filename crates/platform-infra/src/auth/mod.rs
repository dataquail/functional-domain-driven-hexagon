//! Authentication and authorization pieces that need no auth module: the cookie codec, the
//! request authenticator seam and its axum extractor, and the authz host config (re-exported
//! from `kernel`, where policies name it).

mod authenticator;
mod cookie_codec;
mod credentials;

pub use authenticator::{
    AuthFailure, Authenticator, Caller, CookieOrBearerAuthenticator, CredentialResolver,
};
pub use cookie_codec::CookieCodec;
pub use credentials::{read_bearer, read_cookie};
pub use kernel::ports::{AppAuthz, CurrentUser, Forbidden, HasPermissions, ResourceNotFound};

#[cfg(test)]
mod authenticator_test;
#[cfg(test)]
mod cookie_codec_test;
#[cfg(test)]
mod credentials_test;
