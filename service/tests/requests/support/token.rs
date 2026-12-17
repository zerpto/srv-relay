use loco_rs::{app::AppContext, auth::jwt::JWT};
use serde_json::{Map, Value};
use uuid::Uuid;

/// A signed access token for a user in `tenant`, shaped like IAM's: the `pid`
/// is `usr-<uuid>` and the `tenant_id` claim is `ten-<uuid>`.
pub fn token_for(ctx: &AppContext, tenant: Uuid) -> String {
    let secret = &ctx.config.get_jwt_config().expect("jwt config").secret;
    let mut claims = Map::new();
    claims.insert(
        "tenant_id".to_string(),
        Value::String(format!("ten-{tenant}")),
    );
    JWT::new(secret)
        .generate_token(3600, format!("usr-{}", Uuid::now_v7()), claims)
        .expect("a token")
}
