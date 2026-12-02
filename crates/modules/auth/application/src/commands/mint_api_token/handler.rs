use auth_domain::api_token::id::ApiTokenId;
use auth_domain::api_token::root_ops::{MintInput, assemble_token, display_prefix, mint};
use auth_domain::domain_services::credential_hash::domain_service::credential_hash;
use auth_domain::ports::repositories::api_token_repository::ApiTokenRepository;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use cqrs::{Failure, HandlerResult};
use kernel::ddd::{PersistenceUnavailable, UserId};
use kernel::ports::{Clock, Crypto};
use time::Duration;
use unit_of_work::{UnitOfWork, WithUnitOfWork};

use super::command::{MintApiTokenCommand, MintedApiToken};

const PUBLIC_ID_BYTES: usize = 4;
const SECRET_BYTES: usize = 32;
const SECONDS_PER_DAY: i64 = 86_400;

/// What the mint core needs; the command is one source, the device-grant poll another.
pub struct MintInputs {
    pub user_id: UserId,
    pub label: String,
    pub expires_in_days: i64,
}

/// The mint without its unit of work, so the device-grant poll can mint and consume its grant in
/// one transaction. Persists only the token's hash.
pub async fn mint_api_token_core(
    tokens: &dyn ApiTokenRepository,
    clock: &dyn Clock,
    crypto: &dyn Crypto,
    inputs: MintInputs,
) -> Result<MintedApiToken, Failure<PersistenceUnavailable>> {
    let public_id: String = crypto
        .random_bytes(PUBLIC_ID_BYTES)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let secret = URL_SAFE_NO_PAD.encode(crypto.random_bytes(SECRET_BYTES));
    let token = assemble_token(&public_id, &secret);
    let now = clock.now();
    let expires_at = now.saturating_add(Duration::seconds(
        inputs.expires_in_days.saturating_mul(SECONDS_PER_DAY),
    ));
    let api_token = mint(MintInput {
        id: ApiTokenId::new(crypto.random_uuid_v4()),
        user_id: inputs.user_id,
        token_hash: credential_hash(&token),
        prefix: display_prefix(&public_id),
        label: inputs.label,
        now,
        expires_at: Some(expires_at),
    });
    tokens.insert_one(&api_token).await?;
    tracing::Span::current().record("user.id", inputs.user_id.to_string());
    Ok(MintedApiToken {
        api_token: api_token.into(),
        token,
    })
}

#[tracing::instrument(name = "mintApiTokenHandler", skip_all, fields(user.id))]
pub async fn mint_api_token_handler(
    tokens: &dyn ApiTokenRepository,
    unit_of_work: &UnitOfWork,
    clock: &dyn Clock,
    crypto: &dyn Crypto,
    command: MintApiTokenCommand,
) -> HandlerResult<MintApiTokenCommand> {
    mint_api_token_core(
        tokens,
        clock,
        crypto,
        MintInputs {
            user_id: command.user_id,
            label: command.label,
            expires_in_days: command.expires_in_days,
        },
    )
    .with_unit_of_work(unit_of_work)
    .await
}
