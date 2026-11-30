use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};

use serde_json::{json, Value};

/// A local stand-in for the Xendit API, which counts what it was asked to
/// create and stops when dropped.
pub struct XenditStub {
    server: tokio::task::JoinHandle<()>,
    pub invoices: Arc<AtomicUsize>,
    pub refunds: Arc<AtomicUsize>,
}

impl XenditStub {
    pub async fn start() -> Self {
        let invoices = Arc::new(AtomicUsize::new(0));
        let refunds = Arc::new(AtomicUsize::new(0));
        let (invoice_count, refund_count) = (invoices.clone(), refunds.clone());
        let app = axum::Router::new()
            .route(
                "/v2/invoices",
                axum::routing::post(move |axum::Json(body): axum::Json<Value>| async move {
                    invoice_count.fetch_add(1, Ordering::SeqCst);
                    let reference = body["external_id"].as_str().unwrap_or_default();
                    axum::Json(json!({
                        "id": format!("xnd-{reference}"),
                        "invoice_url": format!("https://checkout.xendit.co/web/xnd-{reference}"),
                        "expiry_date": "2099-01-01T00:00:00.000Z",
                    }))
                }),
            )
            .route(
                "/refunds",
                axum::routing::post(move |axum::Json(body): axum::Json<Value>| async move {
                    refund_count.fetch_add(1, Ordering::SeqCst);
                    axum::Json(json!({
                        "id": "rfd-1",
                        "reference_id": body["reference_id"],
                        "status": "PENDING",
                    }))
                }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:18766")
            .await
            .expect("port 18766 is free");
        let server = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        Self {
            server,
            invoices,
            refunds,
        }
    }
}

impl Drop for XenditStub {
    fn drop(&mut self) {
        self.server.abort();
    }
}
