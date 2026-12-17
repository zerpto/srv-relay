use tonic::{transport::Server, Request, Response, Status};
use zerpto_core::iam::pb::{
    authorization_server::{Authorization, AuthorizationServer},
    AuthorizeRequest, AuthorizeResponse, Decision,
};

/// IAM's `Authorization` on the port `config/test.yaml` points at, allowing
/// every permission. It stops when dropped.
pub struct AuthorizationStub(tokio::task::JoinHandle<()>);

struct AllowAll;

#[tonic::async_trait]
impl Authorization for AllowAll {
    async fn authorize(
        &self,
        _request: Request<AuthorizeRequest>,
    ) -> Result<Response<AuthorizeResponse>, Status> {
        Ok(Response::new(AuthorizeResponse {
            decision: Decision::Allowed.into(),
            feature_key: String::new(),
            feature_name: String::new(),
        }))
    }
}

impl AuthorizationStub {
    pub async fn start() -> Self {
        let addr = "127.0.0.1:18866".parse().unwrap();
        let stub = Self(tokio::spawn(async move {
            Server::builder()
                .add_service(AuthorizationServer::new(AllowAll))
                .serve(addr)
                .await
                .unwrap();
        }));
        // Let it bind before the first request.
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        stub
    }
}

impl Drop for AuthorizationStub {
    fn drop(&mut self) {
        self.0.abort();
    }
}
