#[cfg(test)]
use crate::EmsState;
#[cfg(test)]
use axum::Router;
#[cfg(test)]
use axum_test::TestServer;
#[cfg(test)]
use sea_orm::Database;

#[cfg(test)]
pub async fn get_test_server(app: Router<EmsState>) -> TestServer {
    let db = Database::connect("postgres://ems:password@localhost:5430/bitpart-ems").await.expect("Failed to connect to database.");

    let state = EmsState {
        db
    };

    let router = app.with_state(state);
    
    TestServer::builder()
        .save_cookies()
        .mock_transport()
        .build(router)
        .unwrap()
}

