#![forbid(unsafe_code)]
#![cfg(target_arch = "wasm32")]
//! SPIKE (ADR-0043): the server as a Cloudflare Worker, the counterpart of
//! `packages/server/src/platform/worker/main.ts`. Each `fetch`, `queue` and `scheduled`
//! invocation builds the whole application over a pool of at most two connections opened through
//! Hyperdrive, serves, drains its background work, and drops everything (ADR-0035 option A).

mod adapters;
mod logging;

use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;

use app::{Application, ApplicationAdapters, ApplicationEnvironment, Authentication};
use axum::body::Body;
use database::Database;
use platform_infra::config::Config;
use platform_infra::cqrs_runtime::EventQueue;
use platform_infra::events::{consume_domain_events, report_dead_letters};
use tower_service::Service;
use worker::{Context, Env, HttpRequest, MessageBatch, ScheduleContext, ScheduledEvent, event};

use crate::adapters::{
    CloudflareDomainEventQueue, HyperdriveConnect, ServiceBindingIssuerTransport, WorkerMessage,
};

const OUTBOX_SWEEP_CRON: &str = "* * * * *";
const SESSION_PURGE_CRON: &str = "0 * * * *";
const OUTBOX_STALE_AFTER: Duration = Duration::from_secs(60);
const SPIKE_BUILD_PATH: &str = "/__spike/build";
const SPIKE_NOOP_PATH: &str = "/__spike/noop";

#[event(start)]
fn start() {
    logging::install();
}

fn lookup(env: &Env, database_url: &str, name: &str) -> Option<String> {
    if name == "DATABASE_URL" {
        return Some(database_url.to_owned());
    }
    env.var(name)
        .ok()
        .map(|value| value.to_string())
        .or_else(|| env.secret(name).ok().map(|value| value.to_string()))
}

/// The binding's `connectionString`, read as the TS server reads it: `alchemy dev` binds a plain
/// object rather than workerd's `Hyperdrive` class, which `Env::hyperdrive` refuses.
fn hyperdrive_connection_string(env: &Env, name: &str) -> worker::Result<String> {
    if let Ok(hyperdrive) = env.hyperdrive(name) {
        return Ok(hyperdrive.connection_string());
    }
    let binding = worker::js_sys::Reflect::get(env, &name.into())?;
    worker::js_sys::Reflect::get(&binding, &"connectionString".into())?
        .as_string()
        .ok_or_else(|| worker::Error::RustError(format!("{name} has no connectionString")))
}

/// Everything one invocation builds: its configuration, its database, the application.
fn build(env: &Env) -> worker::Result<Application> {
    let database_url = hyperdrive_connection_string(env, "APP_DB")?;
    let config = Config::from_lookup(|name| lookup(env, &database_url, name))
        .map_err(|error| worker::Error::RustError(error.to_string()))?;
    let pg_config = tokio_postgres::Config::from_str(&database_url)
        .map_err(|error| worker::Error::RustError(error.to_string()))?;
    let database = Database::connect_with(
        &database::Config::new(database_url.clone()).behind_transaction_pooler(true),
        Arc::new(HyperdriveConnect::new(pg_config)?),
    )
    .map_err(|error| worker::Error::RustError(error.to_string()))?;

    let mut environment = ApplicationEnvironment::new(
        database,
        config,
        Authentication::Live,
        ApplicationAdapters {
            issuer_transport: Arc::new(ServiceBindingIssuerTransport::new(
                env.service("IDENTITY")?,
            )),
        },
    );
    environment.queue = EventQueue::External(Arc::new(CloudflareDomainEventQueue::new(
        env.queue("DOMAIN_EVENTS")?,
    )));

    app::build_application(environment).map_err(|error| worker::Error::RustError(error.to_string()))
}

fn empty(status: u16) -> worker::Result<http::Response<Body>> {
    http::Response::builder()
        .status(status)
        .body(Body::empty())
        .map_err(|error| worker::Error::RustError(error.to_string()))
}

#[event(fetch)]
async fn fetch(
    request: HttpRequest,
    env: Env,
    ctx: Context,
) -> worker::Result<http::Response<Body>> {
    match request.uri().path() {
        SPIKE_NOOP_PATH => return empty(204),
        SPIKE_BUILD_PATH => {
            drop(build(&env)?);
            return empty(204);
        }
        _ => {}
    }

    let Application {
        mut router,
        execution_context,
        ..
    } = build(&env)?;
    let response = router.call(request).await;
    ctx.wait_until(async move { execution_context.drain().await });
    response.map_err(|infallible| match infallible {})
}

#[event(queue)]
async fn queue(
    batch: MessageBatch<serde_json::Value>,
    env: Env,
    _ctx: Context,
) -> worker::Result<()> {
    let application = build(&env)?;
    let messages = batch
        .messages()?
        .into_iter()
        .map(WorkerMessage::new)
        .collect::<Vec<_>>();
    let dead_letter_queue = env
        .var("DOMAIN_EVENTS_DEAD_LETTER_QUEUE")
        .map(|value| value.to_string())
        .unwrap_or_default();
    let runtime = &application.runtime;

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
    application.execution_context.drain().await;
    Ok(())
}

#[event(scheduled)]
async fn scheduled(event: ScheduledEvent, env: Env, _ctx: ScheduleContext) {
    let cron = event.cron();
    let outcome = match cron.as_str() {
        OUTBOX_SWEEP_CRON => match build(&env) {
            Ok(application) => application
                .runtime
                .sweep_outbox(OUTBOX_STALE_AFTER)
                .await
                .map(|swept| tracing::info!(swept, "[outbox] swept"))
                .map_err(|defect| defect.to_string()),
            Err(error) => Err(error.to_string()),
        },
        // `jobs` has no purge yet (Phase 4); the Worker would call it here.
        SESSION_PURGE_CRON => {
            tracing::info!("[jobs] session purge is not ported yet");
            Ok(())
        }
        other => Err(format!("No job is scheduled on \"{other}\"")),
    };
    if let Err(error) = outcome {
        tracing::error!(%error, cron, "scheduled job failed");
    }
}
