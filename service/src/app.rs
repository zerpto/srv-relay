use async_trait::async_trait;
use loco_rs::{
    app::{AppContext, Hooks, Initializer},
    bgworker::{BackgroundWorker, Queue},
    boot::{create_app, BootResult, StartMode},
    config::Config,
    controller::AppRoutes,
    db::truncate_table,
    environment::Environment,
    task::Tasks,
    Result,
};
use migration::Migrator;
use std::path::Path;

use zerpto_core::{
    bootstrap,
    events::{cleanup::OutboxCleanup, outbox},
    iam::IamAuthorizer,
    initializers::{Authorization, Events, NotFound, QueryLog, Sentry},
};

use crate::{
    events::subscriptions::subscriptions,
    http,
    initializers::grpc::GrpcServer,
    models::_entities::{message_attempts, messages, payment_pages, refunds, xendit_callbacks},
    tasks::{
        messages_cleanup::MessagesCleanup, relay_retry::RelayRetry,
        xendit_callbacks::XenditCallbacks,
    },
    workers::{relay::RelayWorker, xendit_callback::XenditCallbackWorker},
};

pub struct App;
#[async_trait]
impl Hooks for App {
    fn app_name() -> &'static str {
        env!("CARGO_CRATE_NAME")
    }

    fn app_version() -> String {
        format!(
            "{} ({})",
            env!("CARGO_PKG_VERSION"),
            option_env!("BUILD_SHA")
                .or(option_env!("GITHUB_SHA"))
                .unwrap_or("dev")
        )
    }

    async fn boot(
        mode: StartMode,
        environment: &Environment,
        config: Config,
    ) -> Result<BootResult> {
        create_app::<Self, Migrator>(mode, environment, config).await
    }

    async fn after_context(ctx: AppContext) -> Result<AppContext> {
        bootstrap::after_context(ctx).await
    }

    async fn initializers(_ctx: &AppContext) -> Result<Vec<Box<dyn Initializer>>> {
        Ok(vec![
            Box::new(Sentry),
            Box::new(NotFound),
            Box::new(Authorization(IamAuthorizer::build)),
            Box::new(QueryLog),
            Box::new(GrpcServer),
            Box::new(Events(subscriptions)),
        ])
    }

    fn routes(_ctx: &AppContext) -> AppRoutes {
        AppRoutes::with_default_routes() // controller routes below
            .add_route(http::manifest::routes())
            .add_routes(http::v1::routing::routes())
    }
    async fn connect_workers(ctx: &AppContext, queue: &Queue) -> Result<()> {
        // Loco registers its own `MailerWorker`.
        queue.register(RelayWorker::build(ctx)).await?;
        queue.register(XenditCallbackWorker::build(ctx)).await?;
        Ok(())
    }

    #[allow(unused_variables)]
    fn register_tasks(tasks: &mut Tasks) {
        tasks.register(RelayRetry);
        tasks.register(MessagesCleanup);
        // tasks-inject (do not remove)
        tasks.register(OutboxCleanup);
        tasks.register(XenditCallbacks);
    }
    async fn truncate(ctx: &AppContext) -> Result<()> {
        truncate_table(&ctx.db, outbox::Entity).await?;
        truncate_table(&ctx.db, message_attempts::Entity).await?;
        truncate_table(&ctx.db, messages::Entity).await?;
        truncate_table(&ctx.db, payment_pages::Entity).await?;
        truncate_table(&ctx.db, refunds::Entity).await?;
        truncate_table(&ctx.db, xendit_callbacks::Entity).await?;
        Ok(())
    }
    async fn seed(_ctx: &AppContext, _base: &Path) -> Result<()> {
        Ok(())
    }
}
