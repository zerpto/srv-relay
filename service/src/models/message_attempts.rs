pub use super::_entities::message_attempts::{ActiveModel, Column, Entity, Model};
use loco_rs::prelude::*;

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {
    async fn before_save<C>(mut self, _db: &C, insert: bool) -> std::result::Result<Self, DbErr>
    where
        C: ConnectionTrait,
    {
        if insert && self.id.is_not_set() {
            self.id = ActiveValue::Set(Uuid::now_v7());
        }
        if !insert && self.updated_at.is_unchanged() {
            self.updated_at = ActiveValue::Set(chrono::Utc::now().into());
        }
        Ok(self)
    }
}

impl Model {
    /// The attempts at one message, first first.
    ///
    /// # Errors
    ///
    /// When the query fails.
    pub async fn for_message<C: ConnectionTrait>(
        db: &C,
        message_id: Uuid,
    ) -> ModelResult<Vec<Self>> {
        Ok(Entity::find()
            .filter(Column::MessageId.eq(message_id))
            .order_by_asc(Column::Number)
            .all(db)
            .await?)
    }
}
