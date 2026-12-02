use kernel::ddd::OrganizationId;
use pretty_assertions::assert_eq;
use uuid::Uuid;

use super::events::{WalletCreated, WalletCredited, WalletDebited};
use super::id::WalletId;

const WALLET: &str = "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa";
const ORGANIZATION: &str = "11111111-1111-1111-1111-111111111111";

fn wallet_id() -> WalletId {
    WalletId::new(Uuid::parse_str(WALLET).unwrap())
}

fn round_trips<E>(event: &E, expected: serde_json::Value)
where
    E: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
{
    let encoded = serde_json::to_value(event).unwrap();
    assert_eq!(encoded, expected);
    assert_eq!(&serde_json::from_value::<E>(encoded).unwrap(), event);
}

#[test]
fn wallet_created_travels_in_the_ts_payload_shape() {
    round_trips(
        &WalletCreated {
            wallet_id: wallet_id(),
            organization_id: OrganizationId::new(Uuid::parse_str(ORGANIZATION).unwrap()),
        },
        serde_json::json!({
            "_tag": "WalletCreated", "walletId": WALLET, "organizationId": ORGANIZATION,
        }),
    );
}

#[test]
fn wallet_credited_and_wallet_debited_encode_whole_amounts_as_json_stringify_does() {
    round_trips(
        &WalletCredited {
            wallet_id: wallet_id(),
            amount: 100.0,
            new_balance: 100.0,
        },
        serde_json::json!({
            "_tag": "WalletCredited", "walletId": WALLET, "amount": 100, "newBalance": 100,
        }),
    );
    round_trips(
        &WalletDebited {
            wallet_id: wallet_id(),
            amount: 30.0,
            new_balance: 70.0,
        },
        serde_json::json!({
            "_tag": "WalletDebited", "walletId": WALLET, "amount": 30, "newBalance": 70,
        }),
    );
}

#[test]
fn a_fractional_amount_keeps_its_fraction_on_the_wire() {
    round_trips(
        &WalletCredited {
            wallet_id: wallet_id(),
            amount: 0.5,
            new_balance: 1.5,
        },
        serde_json::json!({
            "_tag": "WalletCredited", "walletId": WALLET, "amount": 0.5, "newBalance": 1.5,
        }),
    );
}
