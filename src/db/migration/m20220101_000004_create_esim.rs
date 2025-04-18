use sea_orm_migration::{prelude::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Esim::Table)
                    .if_not_exists()
                    .col(ColumnDef::new(Esim::Id).uuid().not_null().primary_key())
                    .col(ColumnDef::new(Esim::BotId).string().not_null())
                    .col(ColumnDef::new(Esim::Code).string().not_null())
                    .col(ColumnDef::new(Esim::SmdpAddr).string().not_null())
                    .col(ColumnDef::new(Esim::Iccid).string().not_null())
                    .col(ColumnDef::new(Esim::Provider).string().not_null())
                    .col(ColumnDef::new(Esim::Used).boolean().not_null())
                    .col(
                        ColumnDef::new(Esim::CreatedAt)
                            .date_time()
                            .default(Expr::current_timestamp())
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Esim::UpdatedAt)
                            .date_time()
                            .default(Expr::current_timestamp())
                            .not_null(),
                    )
                    .to_owned(),
            )
            .await?;


        // TODO: the below syntax on postgres
        // let db = manager.get_connection();

        // db.execute_unprepared(
        //     "CREATE OR REPLACE FUNCTION update_modified_column()
        //     RETURNS TRIGGER AS $
        //     BEGIN
        //         NEW.updated_at = now();
        //         RETURN NEW;
        //     END;
        //     $ language 'plpgsql';

        //     CREATE TRIGGER update_member_table
        //         BEFORE UPDATE ON member
        //         FOR EACH ROW EXECUTE FUNCTION update_modified_column();
        //     ",
        // )
        // .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Esim::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Esim {
    Table,
    Id,
    BotId,
    Provider,
    Iccid,
    SmdpAddr,
    Code,
    Used,
    CreatedAt,
    UpdatedAt
    // Member of list
}
