use auth_domain::auth_identity::root::AuthIdentityRoot;
use database::rows::AuthIdentityRow;
use kernel::ddd::UserId;
use platform_infra::database::ColumnMap;

pub const COLUMNS: &ColumnMap = &[("subject", "subject")];

pub fn to_domain(row: AuthIdentityRow) -> AuthIdentityRoot {
    AuthIdentityRoot {
        subject: row.subject,
        user_id: UserId::new(row.user_id),
        provider: row.provider,
    }
}
