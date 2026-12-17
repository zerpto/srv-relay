# Zerpto relay service

The gate between Zerpto and external parties. It sends outbound messages (email,
SMS, push, WhatsApp) and webhooks, and takes in data from third parties (pulling
from external endpoints, receiving webhooks and websocket streams). It owns how
to talk to outsiders (provider credentials, delivery, retries, signature checks,
delivery logs, connections); domain services own what the data means. Rust on
[Loco](https://loco.rs), with everything shared across services in the
`zerpto-core` crate. Agents and contributors: read [AGENTS.md](AGENTS.md) first.

## REST contract

[`contract.openapi/specs/services/relay.yaml`](../../contract.openapi/specs/services/relay.yaml)
(notification settings and webhooks today). The spec is the source of truth:
change it first, then the code.

The service was called `notification`, then `integration`. The job queue is `relay`
(worker `RelayWorker`, `RELAY_REDIS_URL`, `RELAY_ENABLED`). It is
`zerpto-core`'s contract with the senders.

## Extension manifest

`relay` is a core extension of IAM. Its manifest, [`../manifest.yaml`](../manifest.yaml), is the
only copy: it declares the `relay.*` permissions. This service serves it at
`http://localhost:4003/manifest.yaml` (`src/http/manifest.rs`, which compiles the file in and fills `remote` from
`EXTENSION_URL`), and IAM fetches it from `RELAY_MANIFEST_URL` when it starts. After changing it, restart IAM.

## Ports

| What | Port | Setting |
|---|---|---|
| HTTP (REST `/v1`, health probes) | `4003` | `PORT` |
| gRPC (service to service) | `5003` | `GRPC_PORT` |

Every Zerpto service has its own pair, so all of them run side by side: Kong
gateway `4000`, then HTTP `400N` and gRPC `500N` for service number N (see the
table in the monorepo README). Peer services are reached through the
`*_GRPC_URL` variables, which default to the peer's gRPC port.

## Run it

```sh
docker compose up -d                       # Postgres, Redis, NATS
cargo loco start --server-and-worker       # HTTP on :4003, gRPC on :5003
curl localhost:4003/_health                # {"ok":true}
```

Health probes are Loco's built-ins: `/_ping` and `/_health` (the process is up) and
`/_readiness` (also pings Postgres, Redis and the cache; `503` when one is down).
They use Loco's plain `{"ok": bool}` body, not the `/v1` envelope.

Needs `protoc` (`brew install protobuf`). Config is in `config/*.yaml` and every
value comes from an env var, so nothing is hard-coded per machine. Put local values
in a `.env` file (copy `.env.example`); it is read at startup and real environment
variables win over it.

| Variable | Used for |
|---|---|
| `DATABASE_URL` | This service's own Postgres database |
| `JWT_SECRET` | Token check; identical in every service |
| `REDIS_URL` | Queue jobs and (production) the idempotency cache |
| `IAM_GRPC_URL` | Permission checks against the IAM service |
| `EVENTS_ENABLED`, `NATS_URL` | Event streaming (off by default in development) |
| `SENTRY_DSN` | Error reporting (off when empty) |
| `WEB_APP_URL` | CORS origin of the web app |
| `SMTP_HOST`, `SMTP_PORT`, `SMTP_TLS`, `SMTP_USER`, `SMTP_PASSWORD` | Mail server (development: Mailpit on `localhost:1025`) |
| `MAIL_FROM` | Sender of every message |

## Messages

Other services queue a `zerpto_core::relay::RelayMessage` on this service's Redis (queue `relay`), so their
`RELAY_REDIS_URL` must be this service's `REDIS_URL`. `RelayWorker` (`src/workers/relay.rs`) records the message
in the message log, renders the template and sends it over SMTP at once (`src/mailers/delivery.rs`).

| Template | Channel | `data` |
|---|---|---|
| `auth.verify_email` | `email` | `name`, `verify_url` |
| `auth.reset_password` | `email` | `name`, `reset_url` |
| `auth.invitation` | `email` | `company`, `accept_url`, `expires_in_days` |

Job data holds reset links and codes, so keep Redis private.

### Message log

Every message is recorded in `messages`, each sending attempt in `message_attempts` (`src/models/messages.rs`). The
id is the sender's (`RelayMessage.id`, set by `zerpto-core` 0.2), so a job queued twice is sent once.

| Status | Meaning |
|---|---|
| `queued` | Received, not tried yet |
| `sending` | An attempt is running |
| `sent` | The mail server accepted it (not proof it reached the inbox). Final |
| `retrying` | An attempt failed; the next one is at `next_attempt_at` |
| `failed` | It will not be sent. Final |

Why an attempt failed (`error_code`, `src/mailers/delivery_error.rs`): `unreachable` (connection, TLS, timeout, no
mailer) and `rejected_temporarily` (SMTP 4xx) are retried; `rejected` (SMTP 5xx), `unknown_template`,
`unsupported_channel` (such as `auth.phone_code` today) and `invalid_data` fail at once.

- Retries: at most 5 attempts, 1 min, 5 min, 30 min and 2 h apart. The scheduler job `relay:retry` (every minute)
  makes the due ones, also attempts whose run stopped and jobs received but never started. The Redis queue itself
  retries nothing; do not set `max_retries`.
- Only metadata is kept. `payload` (the job's `data`) is kept while the message may still be sent and cleared once
  it is `sent` or `failed`; it is never logged or returned.
- Every change to `sent`, `retrying` or `failed` publishes `zerpto.relay.message.updated`
  ([schema](../../contract.event/events/relay/message.updated.schema.json)), for messages with a tenant only
  (events need one).
- Tenants read their log with `GET /v1/relay/messages` and `GET /v1/relay/messages/{id}`, which need
  `zerpto.relay.messages.read`. Ops read the tables.
- `relay:messages-cleanup` (daily 03:30) deletes messages older than `RELAY_LOG_RETENTION_DAYS` (default 90).

## Service dependencies

The gRPC contracts live in `contract.proto`; peers are reached through the
`*_GRPC_URL` variables (see the Ports table for their defaults). Keep both
tables current when a call is added or removed.

### Services that depend on this service

Who calls or listens to this service, and what they need from it.

| Service | Communication | What it needs | Status now |
| --- | --- | --- | --- |
| IAM | Queue job (Redis, queue `relay`, `RelayWorker`) | Confirmation, reset-password, phone-code and invitation messages (`auth.*` templates) | Email is delivered when IAM has `RELAY_ENABLED=true`; phone codes fail (no SMS or WhatsApp provider yet) |
| Billing | Queue job (Redis, queue `relay`, `RelayWorker`) | Billing reminders (template `billing.notice`, name not agreed yet) | Billing side is stubbed: no recipients yet |
| Billing | gRPC (`zerpto.relay.v1` `PaymentGatewayService.CreatePaymentPage`, `CreateRefund`, port `5003`) | Payment pages and refunds | Served here; billing calls it |
| Billing | Events `zerpto.relay.payment-page.updated`, `zerpto.relay.refund.updated` | How a payment or refund ended | Published here; billing consumes them |
| Any sender (IAM, Billing) | Event `zerpto.relay.message.updated` | Whether a message it queued was sent, is retried or failed | Published here; no consumer yet |
| Web app (tenant admins) | REST `GET /v1/relay/messages`, `GET /v1/relay/messages/{id}` | The message log of the tenant | Built; no screen yet |
| Xendit (external) | HTTPS webhook, `POST /v1/relay/xendit` | Reports on payment pages and refunds, verified by `X-CALLBACK-TOKEN` | Built; Xendit's callback URL points here |

### Services this service depends on

What this service needs from other services. Rows marked "Wired" call the peer and fail closed with `503` when it cannot answer.

| Affected endpoint | Service needed | Communication | Reason | Status now |
| --- | --- | --- | --- | --- |
| `CreatePaymentPage`, `CreateRefund` | Xendit (external) | HTTPS (`XENDIT_SECRET_API_KEY`) | Payment pages and refunds | Wired; keys come from the environment only |
| `GET /v1/relay/messages`, `GET /v1/relay/messages/{id}` | IAM | gRPC (`zerpto.iam.v1` `Authorization/Authorize`, `IAM_GRPC_URL`) | Permission check on every request (`zerpto.relay.messages.read`) | Wired |

## Payments

Relay is the only service that talks to Xendit. Another service asks over gRPC
(`zerpto.relay.v1`, rules in the proto), and relay answers later with an event.

- `POST /v1/relay/xendit` checks `X-CALLBACK-TOKEN`, stores the call and answers
  `200`. A job applies it; the scheduler runs `xendit:callbacks` every 5 minutes
  for any job that never finished, so **run the scheduler**
  (`cargo loco start --all`, or one `cargo loco scheduler` process).
- Events need `EVENTS_ENABLED=true` to leave the outbox.
- `external_id` and a refund's `reference_id` at Xendit are relay's own row ids,
  not the caller's reference.
- gRPC calls are not authenticated yet: never expose port `5003`.

### Events

The contracts live in [contract.event](../../contract.event/README.md); the schema
is the only source of truth for fields, values and consumer guidance. Relay
publishes both in the transaction that records the outcome, on stream `RELAY`.

| Subject | Published when | Schema |
|---|---|---|
| `zerpto.relay.payment-page.updated` | A payment page's status changes after Xendit reports on it (`paid`, `expired` or `failed`) | [schema](../../contract.event/events/relay/payment-page.updated.schema.json) |
| `zerpto.relay.refund.updated` | A refund ends, succeeded or failed | [schema](../../contract.event/events/relay/refund.updated.schema.json) |

To change an event, change the schema in contract.event first, then the code.

| Variable | Used for |
|---|---|
| `XENDIT_SECRET_API_KEY` | Payment pages and refunds. Empty: those calls fail with `UNAVAILABLE` |
| `XENDIT_CALLBACK_TOKEN` | The webhook's token. Empty: every call is refused with `401` |

## The HTTP layer

Every endpoint lives under `src/http/<version>/` in three folders, and the
pieces they use come from `zerpto_core::http`:

```
src/http/v1/
  requests/     what the client sends, with validate()
  response/     what the service returns (DTOs)
  controllers/  handlers: parse, call a model method, render
  routing.rs    which handler answers which path
```

Adding an endpoint, for example `POST /v1/widgets` (names are illustrative):

**1. Response** (`response/widgets.rs`). DTOs derive `TS` for TypeScript
bindings, and ids leave the service in their prefixed form.

```rust
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use zerpto_core::http::ids::ApiIds;

use crate::models::widgets;

#[derive(Debug, Serialize, Deserialize, TS)]
pub struct Widget {
    pub id: String,
    pub name: String,
}

impl From<&widgets::Model> for Widget {
    fn from(widget: &widgets::Model) -> Self {
        Self { id: ApiIds::new(widgets::PREFIX).encode(&widget.id), name: widget.name.clone() }
    }
}
```

**2. Request** (`requests/widgets.rs`). Rules go on the fields with the
`validator` crate, and `ValidatedJson` checks them before the handler runs.
Shared rules (`name`, `code`, `amount`, `tax_id`, `date`) are in
`zerpto_core::validation::rules`; a rule that spans fields is one struct-level
`schema` rule (for example `rules::date_range`). `into_domain()` then trims and
parses the checked body into the value the model takes.

```rust
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use validator::Validate;

#[derive(Debug, Deserialize, Serialize, Validate, TS)]
pub struct CreateWidgetRequest {
    #[validate(custom(function = "zerpto_core::validation::rules::name"))]
    pub name: String,
}

impl CreateWidgetRequest {
    #[must_use]
    pub fn into_domain(self) -> String {
        self.name.trim().to_string()
    }
}
```

A failed rule never reaches the handler. The client gets a `422` with every
problem listed (see "What the client sees"). Rules that need the database, such
as uniqueness, belong on the model and return a `409`.

**3. Controller** (`controllers/widgets.rs`). Keep it thin: check who is calling,
take the checked body, call the model, render with `json(status, data, meta)`.

```rust
use axum::{extract::State, http::StatusCode};
use loco_rs::prelude::*;
use zerpto_core::{
    helpers::json,
    http::{
        envelope::EmptyMeta, ids::{ApiIds, TENANT}, problem::ApiResult,
        session::CurrentSession,
    },
    validation::ValidatedJson,
};

use crate::{http::v1::{requests::widgets::CreateWidgetRequest, response::widgets::Widget}, models::widgets};

#[debug_handler]
pub async fn create(
    session: CurrentSession,
    State(ctx): State<AppContext>,
    ValidatedJson(body): ValidatedJson<CreateWidgetRequest>,
) -> ApiResult {
    // Asks the IAM service, every time; 403 if not allowed.
    session.require_any(&ctx, &["widgets.manage"]).await?;
    let tenant_id = ApiIds::new(TENANT).require(session.require_tenant()?)?;

    let widget = widgets::Model::create(&ctx.db, tenant_id, body.into_domain()).await?;
    Ok(json(StatusCode::CREATED, Widget::from(&widget), EmptyMeta::default()))
}
```

**4. Route** (`routing.rs`). A route group has one prefix, so add one `Routes`
per controller to the returned list. Keep the `with_request_id` layer so errors
quote the request id.

```rust
Routes::new()
    .prefix("/v1/widgets")
    .add("/", post(widgets::create))
    .layer(from_fn(with_request_id)),
```

Declare each new file in its folder's `mod.rs`; a handler that is not routed
returns 404.

### What the client sees

Success is always `{ "data": ..., "meta": {...} }`. Errors are always
`{ "error": { "message", "request_id" } }`, plus `details` (a list of
`{field, message}`) on a failed validation (`422`); there is no `code` or
`field`, so clients go by the HTTP status. Build errors with `Problem::bad_request`, `unauthorized`, `forbidden`,
`not_found`, `conflict` or `unprocessable`. Any other error (a database failure,
for instance) becomes a generic `500 internal_error`, is logged and goes to
Sentry with the request id.

### Lists and paging

```rust
Query(paging): Query<Paging>,     // ?page=2&per_page=25 (default 25, max 100)
uri: Uri,
// ...
let page = widgets::Model::list(&ctx.db, tenant_id, &paging.resolve()?).await?;
Ok(json(
    StatusCode::OK,
    page.page.iter().map(Widget::from).collect::<Vec<_>>(),
    PageListMeta { pagination: PagePagination::new(&page.meta, &uri) },
))
```

For long or fast-changing lists use `CursorPaging` (`?limit=&cursor=`) and
`CursorListMeta` instead. `meta.pagination` carries `self`, `first`, `prev`,
`next` and `last` links.

### Ids

Inside the service, an id is a plain UUIDv7. Over HTTP it is prefixed:
`wdg-0191a3c2-...`. Encode with `ApiIds::new(PREFIX).encode(&id)`, decode with
`ApiIds::new(PREFIX).require(text)?` (a wrong prefix or a malformed id is a `404`).
Register a new prefix in `zerpto-core`'s `http/ids.rs`; prefixes are unique across
all services.

### Other helpers

- **Create endpoints that must not run twice:** `idempotency::IdempotencyKey`
  (`from_headers`, `recall`, `remember`) (the `Idempotency-Key` header, kept 24 hours).
- **PATCH bodies:** `Nullable<T>` tells a missing field from `null` from a value.
- **Query-string dates and timestamps:** `filters::QueryParam::new(value, name, code).timestamp()` / `.date()`.
- **Money and quantity:** strings, never floats; see `helpers::{format_amount,
  format_price, format_quantity, parse_amount}`.
- **Uploads and downloads:** `storage::uploads::MultipartFiles`, `storage::sniff::Sniffed`,
  `storage::file_links::FileLinks` (feature `storage`).

### Testing an endpoint

Request tests boot the app against the test Postgres (`config/test.yaml`, which
recreates the database on each run). See `tests/requests/health.rs`, which checks the built-in probes:

```rust
request::<App, _, _>(|request, _ctx| async move {
    let response = request.get("/_health").await;
    assert_eq!(response.status_code(), 200);
}).await;
```

Endpoints that need a signed-in caller need a token signed with the test
`JWT_SECRET`, and a stand-in for the IAM service, since permission checks
call it over gRPC.

## More

- [AGENTS.md](AGENTS.md): architecture, rules and every building block (events,
  queue jobs, scheduler, storage, relay, Sentry).
- [Loco documentation](https://loco.rs/docs/)
