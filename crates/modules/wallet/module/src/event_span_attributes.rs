use cqrs::EventSpanAttributes;
use wallet_domain::wallet::events::{WalletCreated, WalletCredited, WalletDebited};

pub fn wallet_event_span_attributes() -> EventSpanAttributes {
    EventSpanAttributes::new()
        .with(|event: &WalletCreated| {
            vec![
                ("wallet.id", event.wallet_id.to_string().into()),
                ("organization.id", event.organization_id.to_string().into()),
            ]
        })
        .with(|event: &WalletCredited| {
            vec![
                ("wallet.id", event.wallet_id.to_string().into()),
                ("wallet.amount", event.amount.into()),
                ("wallet.new_balance", event.new_balance.into()),
            ]
        })
        .with(|event: &WalletDebited| {
            vec![
                ("wallet.id", event.wallet_id.to_string().into()),
                ("wallet.amount", event.amount.into()),
                ("wallet.new_balance", event.new_balance.into()),
            ]
        })
}
