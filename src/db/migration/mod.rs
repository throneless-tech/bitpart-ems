use anyhow;

pub use sea_orm_migration::prelude::*;

mod m20220101_000001_create_table;
mod m20220101_000002_create_member;
mod m20220101_000003_create_token;
mod m20220101_000004_create_esim;


pub struct Migrator; 

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m20220101_000001_create_table::Migration),
            Box::new(m20220101_000002_create_member::Migration),
            Box::new(m20220101_000003_create_token::Migration),
            Box::new(m20220101_000004_create_esim::Migration)
        ]
    }
}

pub async fn migrate(uri: &str) -> Result<(), anyhow::Error> {
    let db = sea_orm::Database::connect(uri).await?;
    Migrator::up(&db, None).await?;
    Ok(())
}