//! The message log: what was sent for the caller's tenant and how it went.

use axum::http::{StatusCode, Uri};
use loco_rs::prelude::*;
use uuid::Uuid;
use zerpto_core::{
    helpers::json,
    http::{
        envelope::{EmptyMeta, PageListMeta, PagePagination},
        ids::ApiIds,
        paging::Paging,
        problem::{ApiResult, Problem},
        session::CurrentSession,
    },
};

use crate::{
    http::{
        ids::{MESSAGE, TENANT},
        v1::{
            requests::messages::MessageQuery,
            response::messages::{Message, MessageDetail},
        },
    },
    models::messages,
};

/// Reading the log needs this key, declared in `../manifest.yaml` as
/// `messages.read`.
const READ: [&str; 1] = ["zerpto.relay.messages.read"];

/// Checks the caller may read the log and returns their tenant.
async fn tenant(session: &CurrentSession, ctx: &AppContext) -> Result<Uuid, Problem> {
    session.require_any(ctx, &READ).await?;
    ApiIds::new(TENANT)
        .parse(session.require_tenant()?)
        .ok_or_else(|| {
            Problem::unauthorized("invalid_token", "Missing, invalid or expired access token.")
        })
}

/// `GET /v1/relay/messages`
///
/// # Errors
///
/// `403` and `503` from the permission check, `400` for bad paging or
/// filters, `500` when the query fails.
#[debug_handler]
pub async fn list(
    session: CurrentSession,
    State(ctx): State<AppContext>,
    uri: Uri,
    Query(paging): Query<Paging>,
    Query(query): Query<MessageQuery>,
) -> ApiResult {
    let tenant_id = tenant(&session, &ctx).await?;
    let pagination = paging.resolve()?;
    let filter = query.into_filter()?;
    let page = messages::Model::list_for_tenant(&ctx.db, tenant_id, &filter, &pagination).await?;
    let items: Vec<Message> = page.page.iter().map(Message::new).collect();
    Ok(json(
        StatusCode::OK,
        items,
        PageListMeta {
            pagination: PagePagination::new(&page.meta, &uri),
        },
    ))
}

/// `GET /v1/relay/messages/{id}`
///
/// # Errors
///
/// `403` and `503` from the permission check, `404` for an id that is not
/// one of the tenant's messages, `500` when a query fails.
#[debug_handler]
pub async fn show(
    session: CurrentSession,
    State(ctx): State<AppContext>,
    Path(id): Path<String>,
) -> ApiResult {
    let tenant_id = tenant(&session, &ctx).await?;
    let id = ApiIds::new(MESSAGE).require(&id)?;
    let (message, attempts) = messages::Model::find_for_tenant(&ctx.db, tenant_id, id)
        .await?
        .ok_or_else(|| Problem::not_found("Not found."))?;
    Ok(json(
        StatusCode::OK,
        MessageDetail::new(&message, &attempts),
        EmptyMeta::default(),
    ))
}
