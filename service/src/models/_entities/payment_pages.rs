//! `SeaORM` entity for the `payment_pages` table.

use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "payment_pages")]
pub struct Model {
    pub created_at: DateTimeWithTimeZone,
    pub updated_at: DateTimeWithTimeZone,
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub requesting_service: String,
    pub reference: Uuid,
    #[sea_orm(column_type = "Decimal(Some((19, 2)))")]
    pub amount: Decimal,
    pub currency: String,
    pub description: String,
    pub payer_email: Option<String>,
    pub success_url: String,
    pub cancel_url: String,
    pub lifetime_seconds: i64,
    pub state: String,
    pub attempted_at: Option<DateTimeWithTimeZone>,
    pub locked_until: Option<DateTimeWithTimeZone>,
    pub gateway_payment_id: Option<String>,
    pub payment_url: Option<String>,
    pub expires_at: Option<DateTimeWithTimeZone>,
    pub status: String,
    pub method: Option<String>,
    pub channel: Option<String>,
    pub paid_at: Option<DateTimeWithTimeZone>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}
