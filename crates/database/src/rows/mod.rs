//! The shared read-model kernel: one struct per table, decoded by column name.

mod auth;
mod billing;
mod organization;
mod platform;
mod todos;
mod users;
mod wallets;

pub use auth::{ApiTokenRow, AuthIdentityRow, DeviceGrantRow, SessionRow};
pub use billing::{SubscriptionRow, WebhookEventRow};
pub use organization::{InvitationRow, MembershipRow, OrganizationRoleRow, OrganizationRow};
pub use platform::{EventOutboxRow, PlatformRoleRow};
pub use todos::TodoRow;
pub use users::UserRow;
pub use wallets::WalletRow;

/// Implements [`crate::FromRow`] by reading each field from the column of the same name.
#[macro_export]
macro_rules! impl_from_row {
    ($row:ident { $($field:ident),* $(,)? }) => {
        impl $crate::FromRow for $row {
            fn from_row(row: &$crate::Row) -> ::std::result::Result<Self, $crate::PgError> {
                Ok(Self {
                    $($field: row.try_get(stringify!($field))?,)*
                })
            }
        }
    };
}
