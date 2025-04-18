use sea_orm_migration::{prelude::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(List::Table)
                    .if_not_exists()
                    .col(ColumnDef::new(List::Id).uuid().not_null().primary_key())
                    .col(ColumnDef::new(List::BotId).uuid().not_null().unique_key())
                    .col(
                        ColumnDef::new(List::CreatedAt)
                            .date_time()
                            .default(Expr::current_timestamp())
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(List::UpdatedAt)
                            .date_time()
                            .default(Expr::current_timestamp())
                            .not_null(),
                    )
                    .to_owned(),
            )
            .await?;

        // let db = manager.get_connection();

        // db.execute_unprepared(
        //     "CREATE OR REPLACE FUNCTION update_modified_column()
        //     RETURNS TRIGGER AS $
        //     BEGIN
        //         NEW.updated_at = now();
        //         RETURN NEW;
        //     END;
        //     $ language 'plpgsql';

        //     CREATE TRIGGER update_list_table
        //         BEFORE UPDATE ON list
        //         FOR EACH ROW EXECUTE FUNCTION update_modified_column();
        //     ",
        // )
        // .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(List::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum List {
    Table,
    Id,
    BotId,
    CreatedAt,
    UpdatedAt
    // Members
}
