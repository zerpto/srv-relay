use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

/// Payment pages and refunds relay asked Xendit for, and the callbacks Xendit
/// sent. No card data is stored.
#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, m: &SchemaManager) -> Result<(), DbErr> {
        let db = m.get_connection();
        db.execute_unprepared(
            "CREATE TABLE payment_pages (
                created_at timestamptz NOT NULL DEFAULT now(),
                updated_at timestamptz NOT NULL DEFAULT now(),
                id uuid PRIMARY KEY,
                tenant_id uuid NOT NULL,
                requesting_service varchar NOT NULL,
                reference uuid NOT NULL,
                amount numeric(19,2) NOT NULL,
                currency varchar NOT NULL,
                description varchar NOT NULL,
                payer_email varchar NULL,
                success_url varchar NOT NULL,
                cancel_url varchar NOT NULL,
                lifetime_seconds bigint NOT NULL,
                state varchar NOT NULL CHECK (state IN ('requested', 'accepted', 'refused')),
                attempted_at timestamptz NULL,
                locked_until timestamptz NULL,
                gateway_payment_id varchar NULL,
                payment_url varchar NULL,
                expires_at timestamptz NULL,
                status varchar NOT NULL CHECK (status IN ('pending', 'paid', 'expired', 'failed')),
                method varchar NULL,
                channel varchar NULL,
                paid_at timestamptz NULL,
                UNIQUE (requesting_service, reference)
            )",
        )
        .await?;
        db.execute_unprepared(
            "CREATE INDEX idx_payment_pages_gateway ON payment_pages (gateway_payment_id)",
        )
        .await?;
        db.execute_unprepared(
            "CREATE TABLE refunds (
                created_at timestamptz NOT NULL DEFAULT now(),
                updated_at timestamptz NOT NULL DEFAULT now(),
                id uuid PRIMARY KEY,
                tenant_id uuid NOT NULL,
                requesting_service varchar NOT NULL,
                reference uuid NOT NULL,
                gateway_payment_id varchar NOT NULL,
                amount numeric(19,2) NOT NULL,
                currency varchar NOT NULL,
                reason varchar NOT NULL,
                state varchar NOT NULL CHECK (state IN ('requested', 'accepted', 'refused')),
                attempted_at timestamptz NULL,
                locked_until timestamptz NULL,
                gateway_refund_id varchar NULL,
                accepted_status varchar NULL CHECK (accepted_status IN ('pending', 'succeeded')),
                status varchar NOT NULL CHECK (status IN ('pending', 'succeeded', 'failed')),
                completed_at timestamptz NULL,
                UNIQUE (requesting_service, reference)
            )",
        )
        .await?;
        db.execute_unprepared(
            "CREATE TABLE xendit_callbacks (
                created_at timestamptz NOT NULL DEFAULT now(),
                updated_at timestamptz NOT NULL DEFAULT now(),
                id uuid PRIMARY KEY,
                payload jsonb NOT NULL,
                processed_at timestamptz NULL
            )",
        )
        .await?;
        db.execute_unprepared(
            "CREATE INDEX idx_xendit_callbacks_pending ON xendit_callbacks (id)
             WHERE processed_at IS NULL",
        )
        .await?;
        Ok(())
    }

    async fn down(&self, m: &SchemaManager) -> Result<(), DbErr> {
        let db = m.get_connection();
        for table in ["xendit_callbacks", "refunds", "payment_pages"] {
            db.execute_unprepared(&format!("DROP TABLE IF EXISTS {table}"))
                .await?;
        }
        Ok(())
    }
}
