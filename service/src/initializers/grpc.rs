use async_trait::async_trait;
use loco_rs::{
    app::{AppContext, Initializer},
    Result,
};

use zerpto_core::settings::CoreSettings;

use crate::grpc::server;

/// Starts the gRPC server next to the HTTP server.
pub struct GrpcServer;

#[async_trait]
impl Initializer for GrpcServer {
    fn name(&self) -> String {
        "grpc-server".to_string()
    }

    async fn before_run(&self, ctx: &AppContext) -> Result<()> {
        if !CoreSettings::load(ctx)?.grpc.enabled {
            return Ok(());
        }
        let ctx = ctx.clone();
        tokio::spawn(async move {
            if let Err(err) = server::serve(ctx).await {
                tracing::error!(error = %err, "gRPC server stopped");
            }
        });
        Ok(())
    }
}
