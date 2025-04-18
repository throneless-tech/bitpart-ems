/** for vpns 
 * properties: 
 * - provider
 * - secret code 
 * - api key 
 * - 
 */

 use sea_orm::entity::prelude::*;
 use serde::{Deserialize, Serialize};
 use uuid;

 #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Eq, Deserialize, Serialize)]
 #[sea_orm(table_name = "vpn_token")]
 pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: uuid::Uuid,
    pub bot_id: String,
    pub provider: String, 
    pub secret: String,
    pub used: bool,
 }

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}