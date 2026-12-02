#![forbid(unsafe_code)]
#![cfg(target_arch = "wasm32")]
//! The server as a Cloudflare Worker (ADR-0043), the counterpart of
//! `packages/server/src/platform/worker/main.ts`. Each `fetch`, `queue` and `scheduled`
//! invocation builds the whole application over a pool of at most two connections opened through
//! Hyperdrive, serves, settles its background work, and drops everything (ADR-0035).
//!
//! wasm32 is `panic = "abort"`: a panic aborts the instance and every request in flight on it,
//! and cqrs' `catch_unwind` cannot turn it into the dispatch's defect here. The workspace's clippy
//! denies and the xtask's `*-no-panics` rules keep panics out of the application.

mod adapters;
mod telemetry;

use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;

use app::{Application, ApplicationAdapters, ApplicationEnvironment, Authentication};
use axum::body::Body;
use database::Database;
use platform_infra::config::Config;
use platform_infra::cqrs_runtime::EventQueue;
use platform_infra::email::{MailerReach, mailer_live};
use platform_infra::events::{consume_domain_events, report_dead_letters};
use platform_infra::runtime::{EmailBinding, HttpClient};
use tower_service::Service;
use url::Url;
use worker::{Context, Env, HttpRequest, MessageBatch, event};

use crate::adapters::{
    CloudflareDomainEventQueue, CloudflareEmailBinding, FetchHttpClient, HyperdriveConnect,
    WorkerMessage,
};

const OUTBOX_SWEEP_CRON: &str = "* * * * *";
const SESSION_PURGE_CRON: &str = "0 * * * *";
const OUTBOX_STALE_AFTER: Duration = Duration::from_secs(60);

#[event(start)]
fn start() {
    telemetry::install();
}

fn failed(error: impl std::fmt::Display) -> worker::Error {
    worker::Error::RustError(error.to_string())
}

/// The string bindings, and `DATABASE_URL` from the `APP_DB` Hyperdrive binding.
fn lookup(env: &Env, database_url: &str, name: &str) -> Option<String> {
    if name == "DATABASE_URL" {
        return Some(database_url.to_owned());
    }
    env.var(name)
        .ok()
        .map(|value| value.to_string())
        .or_else(|| env.secret(name).ok().map(|value| value.to_string()))
}

/// `alchemy dev` binds a plain object rather than workerd's `Hyperdrive` class, which
/// `Env::hyperdrive` refuses, so the connection string is read off it as the TS server reads it.
fn hyperdrive_connection_string(env: &Env, name: &str) -> worker::Result<String> {
    if let Ok(hyperdrive) = env.hyperdrive(name) {
        return Ok(hyperdrive.connection_string());
    }
    let binding = worker::js_sys::Reflect::get(env, &name.into())?;
    worker::js_sys::Reflect::get(&binding, &"connectionString".into())?
        .as_string()
        .ok_or_else(|| failed(format!("{name} has no connectionString")))
}

/// What every invocation reads first: its configuration and the database behind Hyperdrive.
struct Platform {
    config: Config,
    database: Database,
}

fn platform(env: &Env) -> worker::Result<Platform> {
    let database_url = hyperdrive_connection_string(env, "APP_DB")?;
    let config = Config::from_lookup(|name| lookup(env, &database_url, name)).map_err(failed)?;
    telemetry::begin_invocation(config.otlp_url.as_ref());
    let pg_config = tokio_postgres::Config::from_str(&database_url).map_err(failed)?;
    let database = Database::connect_with(
        &database::Config::new(database_url).behind_transaction_pooler(true),
        Arc::new(HyperdriveConnect::new(pg_config)?),
    )
    .map_err(failed)?;
    Ok(Platform { config, database })
}

fn email_binding(env: &Env) -> Option<Arc<dyn EmailBinding>> {
    env.send_email("EMAIL")
        .ok()
        .map(|binding| Arc::new(CloudflareEmailBinding::new(binding)) as Arc<dyn EmailBinding>)
}

/// One invocation's application, and where its spans go once it has settled.
struct Invocation {
    application: Application,
    otlp_url: Option<Url>,
}

impl Invocation {
    /// Waits for every task the invocation left running, then exports its spans; the
    /// application is dropped only after both.
    async fn settle(self) {
        self.application.execution_context.drain().await;
        if let Some(url) = self.otlp_url {
            telemetry::flush(url).await;
        }
        drop(self.application);
    }
}

fn build(env: &Env) -> worker::Result<Invocation> {
    let Platform { config, database } = platform(env)?;
    let otlp_url = config.otlp_url.clone();
    let http: Arc<dyn HttpClient> = Arc::new(FetchHttpClient::global());
    let issuer = Arc::new(FetchHttpClient::service_binding(env.service("IDENTITY")?));
    let mailer = mailer_live(
        &config,
        MailerReach {
            http: Arc::clone(&http),
            email_binding: email_binding(env),
            database: database.clone(),
        },
    )
    .map_err(failed)?;
    let adapters = ApplicationAdapters::live(&config, http, issuer);

    let mut environment =
        ApplicationEnvironment::new(database, config, Authentication::Live, adapters);
    environment.mailer = mailer;
    environment.queue = EventQueue::External(Arc::new(CloudflareDomainEventQueue::new(
        env.queue("DOMAIN_EVENTS")?,
    )));

    let application = app::build_application(environment).map_err(failed)?;
    Ok(Invocation {
        application,
        otlp_url,
    })
}

#[event(fetch)]
async fn fetch(
    request: HttpRequest,
    env: Env,
    ctx: Context,
) -> worker::Result<http::Response<Body>> {
    let mut invocation = build(&env)?;
    let response = invocation.application.router.call(request).await;
    ctx.wait_until(invocation.settle());
    response.map_err(|infallible| match infallible {})
}

#[event(queue)]
async fn queue(
    batch: MessageBatch<serde_json::Value>,
    env: Env,
    _ctx: Context,
) -> worker::Result<()> {
    let invocation = build(&env)?;
    let messages = batch
        .messages()?
        .into_iter()
        .map(WorkerMessage::new)
        .collect::<Vec<_>>();
    let dead_letter_queue = env
        .var("DOMAIN_EVENTS_DEAD_LETTER_QUEUE")
        .map(|value| value.to_string())
        .unwrap_or_default();
    let runtime = &invocation.application.runtime;

    if batch.queue() == dead_letter_queue {
        report_dead_letters(runtime.unhandled_failures().as_ref(), &messages);
    } else {
        let ledger = runtime.delivery_ledger();
        consume_domain_events(
            runtime.event_bus(),
            runtime.unit_of_work(),
            ledger.as_ref(),
            &messages,
        )
        .await;
    }
    invocation.settle().await;
    Ok(())
}

async fn sweep_outbox(env: &Env) -> Result<(), String> {
    let invocation = build(env).map_err(|error| error.to_string())?;
    let swept = invocation
        .application
        .runtime
        .sweep_outbox(OUTBOX_STALE_AFTER)
        .await
        .map_err(|defect| defect.to_string())?;
    tracing::info!(swept, "[outbox] swept");
    invocation.settle().await;
    Ok(())
}

async fn purge_expired_sessions(env: &Env) -> Result<(), String> {
    let Platform { config, database } = platform(env).map_err(|error| error.to_string())?;
    let outcome = jobs::purge_expired_sessions(&database).await;
    if let Some(url) = config.otlp_url {
        telemetry::flush(url).await;
    }
    outcome.map(|_| ()).map_err(|failure| failure.to_string())
}

async fn scheduled_job(cron: &str, env: &Env) -> Result<(), String> {
    match cron {
        OUTBOX_SWEEP_CRON => sweep_outbox(env).await,
        SESSION_PURGE_CRON => purge_expired_sessions(env).await,
        other => Err(format!("No job is scheduled on \"{other}\"")),
    }
}

/// Exported by hand in the shape `#[event(scheduled)]` expands to, except that a failed job
/// rejects the invocation, as the TS handler's rejected promise does; the macro's export always
/// resolves.
mod scheduled_export {
    use worker::wasm_bindgen::JsValue;
    use worker::wasm_bindgen::prelude::wasm_bindgen;

    #[wasm_bindgen(
        wasm_bindgen = ::worker::wasm_bindgen,
        wasm_bindgen_futures = ::worker::wasm_bindgen_futures,
        js_sys = ::worker::js_sys
    )]
    pub async fn scheduled(
        event: ::worker::worker_sys::ScheduledEvent,
        env: ::worker::Env,
        _ctx: ::worker::worker_sys::ScheduleContext,
    ) -> Result<JsValue, JsValue> {
        let cron = worker::ScheduledEvent::from(event).cron();
        std::panic::AssertUnwindSafe(worker::observability::in_current_span(async move {
            super::scheduled_job(&cron, &env).await.map_err(|error| {
                tracing::error!(%error, cron, "scheduled job failed");
                JsValue::from(worker::js_sys::Error::new(&error))
            })?;
            Ok(JsValue::UNDEFINED)
        }))
        .await
    }
}
