use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

/// Where sending a message has got to.
const STATUSES: [&str; 5] = ["queued", "sending", "sent", "retrying", "failed"];

/// How one attempt ended (`sending` while it runs).
const ATTEMPT_STATUSES: [&str; 3] = ["sending", "sent", "failed"];

/// The message log: every message other services queue, and each attempt to
/// send it. Metadata only: `payload` holds the values the template is rendered
/// from while the message may still be sent, and is cleared once it is final.
#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, m: &SchemaManager) -> Result<(), DbErr> {
        m.create_table(messages()).await?;
        // A tenant's list, newest first (ids are UUIDv7).
        m.create_index(
            Index::create()
                .name("idx_messages_tenant")
                .table("messages")
                .col("tenant_id")
                .col("id")
                .to_owned(),
        )
        .await?;
        // What the retry task looks for: messages not yet final.
        m.create_index(
            Index::create()
                .name("idx_messages_pending")
                .table("messages")
                .col("next_attempt_at")
                .and_where(Expr::col("status").is_in(["queued", "sending", "retrying"]))
                .to_owned(),
        )
        .await?;
        // The retention cleanup.
        m.create_index(
            Index::create()
                .name("idx_messages_created_at")
                .table("messages")
                .col("created_at")
                .to_owned(),
        )
        .await?;

        m.create_table(message_attempts()).await?;
        m.create_index(
            Index::create()
                .name("idx_message_attempts_number")
                .table("message_attempts")
                .col("message_id")
                .col("number")
                .unique()
                .to_owned(),
        )
        .await
    }

    async fn down(&self, m: &SchemaManager) -> Result<(), DbErr> {
        for table in ["message_attempts", "messages"] {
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

fn messages() -> TableCreateStatement {
    Table::create()
        .table("messages")
        .if_not_exists()
        .col(timestamp("created_at"))
        .col(timestamp("updated_at"))
        // The sender's id for the message when it gave one.
        .col(ColumnDef::new("id").uuid().not_null().primary_key())
        .col(ColumnDef::new("tenant_id").uuid().null())
        .col(ColumnDef::new("source_service").string().null())
        .col(ColumnDef::new("channel").string().not_null())
        .col(ColumnDef::new("template").string().not_null())
        .col(ColumnDef::new("recipient").string().not_null())
        .col(
            ColumnDef::new("status")
                .string()
                .not_null()
                .check(Expr::col("status").is_in(STATUSES)),
        )
        .col(ColumnDef::new("attempts").integer().not_null().default(0))
        .col(
            ColumnDef::new("next_attempt_at")
                .timestamp_with_time_zone()
                .null(),
        )
        // While an attempt runs, no other run may start one.
        .col(
            ColumnDef::new("locked_until")
                .timestamp_with_time_zone()
                .null(),
        )
        .col(ColumnDef::new("last_error_code").string().null())
        .col(ColumnDef::new("sent_at").timestamp_with_time_zone().null())
        // The job's `data`, kept only until the message is `sent` or `failed`.
        .col(ColumnDef::new("payload").json_binary().null())
        .to_owned()
}

fn message_attempts() -> TableCreateStatement {
    Table::create()
        .table("message_attempts")
        .if_not_exists()
        .col(timestamp("created_at"))
        .col(timestamp("updated_at"))
        .col(ColumnDef::new("id").uuid().not_null().primary_key())
        .col(ColumnDef::new("message_id").uuid().not_null())
        .col(ColumnDef::new("number").integer().not_null())
        .col(
            ColumnDef::new("status")
                .string()
                .not_null()
                .check(Expr::col("status").is_in(ATTEMPT_STATUSES)),
        )
        .col(ColumnDef::new("error_code").string().null())
        .col(ColumnDef::new("error_message").string().null())
        .col(
            ColumnDef::new("started_at")
                .timestamp_with_time_zone()
                .not_null(),
        )
        .col(
            ColumnDef::new("finished_at")
                .timestamp_with_time_zone()
                .null(),
        )
        .foreign_key(
            ForeignKey::create()
                .name("fk_message_attempts_message")
                .from("message_attempts", "message_id")
                .to("messages", "id")
                .on_delete(ForeignKeyAction::Cascade),
        )
        .to_owned()
}
