use loco_rs::{app::AppContext, Error, Result};
use tonic::transport::Server;
use zerpto_core::{
    grpc::{health::HealthService, pb::health_v1::health_server::HealthServer},
    settings::CoreSettings,
};
use zerpto_proto::relay::v1::payment_gateway_service_server::PaymentGatewayServiceServer;

use crate::grpc::payment_gateway::PaymentGateway;

/// Serves this service's gRPC API until the process stops. Add each service
/// this one owns with another `.add_service(...)` below.
///
/// # Errors
///
/// When the address is invalid or the server fails.
pub async fn serve(ctx: AppContext) -> Result<()> {
    let settings = CoreSettings::load(&ctx)?;
    let addr = settings.grpc.bind_addr()?;

    tracing::info!(%addr, "gRPC server listening");
    Server::builder()
        .add_service(HealthServer::new(HealthService {
            service: settings.service,
        }))
        .add_service(PaymentGatewayServiceServer::new(PaymentGateway::new(
            &ctx,
        )))
        .serve(addr)
        .await
        .map_err(|e| Error::string(&format!("gRPC server failed: {e}")))
}
