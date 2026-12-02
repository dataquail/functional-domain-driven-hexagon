use kernel::ddd::UserId;

/// The issuer's subject, linked to the user it signs in as. Written once, at first sign-in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthIdentityRoot {
    pub subject: String,
    pub user_id: UserId,
    pub provider: String,
}
