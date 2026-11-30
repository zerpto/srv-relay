use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

/// How far a request to Xendit has got.
const STATES: [&str; 3] = ["requested", "accepted", "refused"];

/// Payment pages and refunds relay asked Xendit for, and the callbacks Xendit
/// sent. No card data is stored.
#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, m: &SchemaManager) -> Result<(), DbErr> {
        m.create_table(payment_pages()).await?;
        // One row per caller and reference: the key of `zerpto.relay.v1`.
        m.create_index(
            Index::create()
                .name("idx_payment_pages_key")
                .table("payment_pages")
                .col("requesting_service")
                .col("reference")
                .unique()
                .to_owned(),
        )
        .await?;
        m.create_index(
            Index::create()
                .name("idx_payment_pages_gateway")
                .table("payment_pages")
                .col("gateway_payment_id")
                .to_owned(),
        )
        .await?;

        m.create_table(refunds()).await?;
        m.create_index(
            Index::create()
                .name("idx_refunds_key")
                .table("refunds")
                .col("requesting_service")
                .col("reference")
                .unique()
                .to_owned(),
        )
        .await?;

        m.create_table(xendit_callbacks()).await?;
        // Only the callbacks still waiting to be applied.
        m.create_index(
            Index::create()
                .name("idx_xendit_callbacks_pending")
                .table("xendit_callbacks")
                .col("id")
                .and_where(Expr::col("processed_at").is_null())
                .to_owned(),
        )
        .await
    }

    async fn down(&self, m: &SchemaManager) -> Result<(), DbErr> {
        for table in ["xendit_callbacks", "refunds", "payment_pages"] {
            m.drop_table(Table::drop().table(table).to_owned()).await?;
        }
        Ok(())
    }
}

/// `created_at` or `updated_at`.
fn timestamp(name: &'static str) -> ColumnDef {
    ColumnDef::new(name)
        .timestamp_with_time_zone()
        .not_null()
        .default(Expr::current_timestamp())
        .to_owned()
}

fn payment_pages() -> TableCreateStatement {
    Table::create()
        .table("payment_pages")
        .if_not_exists()
        .col(timestamp("created_at"))
        .col(timestamp("updated_at"))
        .col(ColumnDef::new("id").uuid().not_null().primary_key())
        .col(ColumnDef::new("tenant_id").uuid().not_null())
        .col(ColumnDef::new("requesting_service").string().not_null())
        .col(ColumnDef::new("reference").uuid().not_null())
        .col(ColumnDef::new("amount").decimal_len(19, 2).not_null())
        .col(ColumnDef::new("currency").string().not_null())
        .col(ColumnDef::new("description").string().not_null())
        .col(ColumnDef::new("payer_email").string().null())
        .col(ColumnDef::new("success_url").string().not_null())
        .col(ColumnDef::new("cancel_url").string().not_null())
        .col(ColumnDef::new("lifetime_seconds").big_integer().not_null())
        .col(
            ColumnDef::new("state")
                .string()
                .not_null()
                .check(Expr::col("state").is_in(STATES)),
        )
        .col(
            ColumnDef::new("attempted_at")
                .timestamp_with_time_zone()
                .null(),
        )
        .col(
            ColumnDef::new("locked_until")
                .timestamp_with_time_zone()
                .null(),
        )
        .col(ColumnDef::new("gateway_payment_id").string().null())
        .col(ColumnDef::new("payment_url").string().null())
        .col(
            ColumnDef::new("expires_at")
                .timestamp_with_time_zone()
                .null(),
        )
        // Whether the money arrived.
        .col(
            ColumnDef::new("status")
                .string()
                .not_null()
                .check(Expr::col("status").is_in(["pending", "paid", "expired", "failed"])),
        )
        .col(ColumnDef::new("method").string().null())
        .col(ColumnDef::new("channel").string().null())
        .col(ColumnDef::new("paid_at").timestamp_with_time_zone().null())
        .to_owned()
}

fn refunds() -> TableCreateStatement {
    Table::create()
        .table("refunds")
        .if_not_exists()
        .col(timestamp("created_at"))
        .col(timestamp("updated_at"))
        .col(ColumnDef::new("id").uuid().not_null().primary_key())
        .col(ColumnDef::new("tenant_id").uuid().not_null())
        .col(ColumnDef::new("requesting_service").string().not_null())
        .col(ColumnDef::new("reference").uuid().not_null())
        .col(ColumnDef::new("gateway_payment_id").string().not_null())
        .col(ColumnDef::new("amount").decimal_len(19, 2).not_null())
        .col(ColumnDef::new("currency").string().not_null())
        .col(ColumnDef::new("reason").string().not_null())
        .col(
            ColumnDef::new("state")
                .string()
                .not_null()
                .check(Expr::col("state").is_in(STATES)),
        )
        .col(
            ColumnDef::new("attempted_at")
                .timestamp_with_time_zone()
                .null(),
        )
        .col(
            ColumnDef::new("locked_until")
                .timestamp_with_time_zone()
                .null(),
        )
        .col(ColumnDef::new("gateway_refund_id").string().null())
        // What the first answer said, repeated to repeated requests.
        .col(
            ColumnDef::new("accepted_status")
                .string()
                .null()
                .check(Expr::col("accepted_status").is_in(["pending", "succeeded"])),
        )
        .col(
            ColumnDef::new("status")
                .string()
                .not_null()
                .check(Expr::col("status").is_in(["pending", "succeeded", "failed"])),
        )
        .col(
            ColumnDef::new("completed_at")
                .timestamp_with_time_zone()
                .null(),
        )
        .to_owned()
}

fn xendit_callbacks() -> TableCreateStatement {
    Table::create()
        .table("xendit_callbacks")
        .if_not_exists()
        .col(timestamp("created_at"))
        .col(timestamp("updated_at"))
        .col(ColumnDef::new("id").uuid().not_null().primary_key())
        .col(ColumnDef::new("payload").json_binary().not_null())
        .col(
            ColumnDef::new("processed_at")
                .timestamp_with_time_zone()
                .null(),
        )
        .to_owned()
}
