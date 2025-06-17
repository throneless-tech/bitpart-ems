pub mod db;

use std::net::SocketAddr;

use anyhow;

use axum::{
    Router,
    body::Body,
    extract::{Json, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::post,
};
use clap::Parser;
use clap_verbosity_flag::Verbosity;

use db::entities::{prelude::*, *};

use figment::{
    Figment,
    providers::{Env, Serialized},
};
use figment_file_provider_adapter::FileAdapter;

use sea_orm::{
    ActiveModelTrait,
    ActiveValue::{self, Set},
    ColumnTrait, Database, DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter,
    QuerySelect,
};
use serde::{Deserialize, Serialize};
use serde_json::json;

use tokio::net::TcpListener;

use tracing::{debug, info};
use tracing_log::AsTrace;

use uuid;

mod utils;

/// the External Memory Service
#[derive(Debug, Parser, Serialize, Deserialize)]
#[command(version, about, long_about = None)]
struct CliArgs {
    /// set the verbosity of logging
    #[command(flatten)]
    verbose: Verbosity,
    /// set the address/port to bind to
    #[arg(short, long)]
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    bind: Option<String>,
    /// database uri
    #[arg(short, long)]
    #[serde(skip_serializing_if = "::std::option::Option::is_none")]
    db: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Config {
    /// set the verbosity of logging
    verbose: Verbosity,
    /// set the address/port to bind to
    bind: String,
    /// database uri
    db: String,
}

#[derive(Debug, Deserialize, Serialize)]
struct EmsClient {
    bot_id: String,
    channel_id: String,
    user_id: String,
}
#[derive(Debug, Deserialize, Serialize)]
struct EmsBody {
    client: EmsClient,
    function_id: String,
    data: EmsData,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct TokenBody {
    bot_id: String,
    tokens: Vec<TokenUpload>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct EsimBody {
    bot_id: String,
    codes: Vec<EsimUpload>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct EsimUpload {
    bot_id: String,
    provider: String,
    code: String,
    iccid: String,
    smdp: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct TokenUpload {
    bot_id: String,
    provider: String,
    secret: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct UploadedRes {
    uploaded: usize,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "method_id")]
enum EmsData {
    AddSelfToList,
    VpnData { quantity: u64 },
    EsimData { provider: String },
    GetProviders,
}

pub struct EmsError(anyhow::Error);

#[derive(Clone)]
pub struct EmsState {
    db: DatabaseConnection,
}

impl IntoResponse for EmsError {
    fn into_response(self) -> axum::response::Response {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Something went wrong {}", self.0),
        )
            .into_response()
    }
}

impl<E> From<E> for EmsError
where
    E: Into<anyhow::Error>,
{
    fn from(err: E) -> Self {
        Self(err.into())
    }
}

#[axum::debug_handler]
async fn handler(
    State(state): State<EmsState>,
    Json(body): Json<EmsBody>,
) -> Result<Response<Body>, EmsError> {
    println!("Body: {:?}", body);
    println!("State.db: {:?}", state.db);
    match body.data {
        EmsData::AddSelfToList => Ok(add_self_to_list(&body.client, &state.db)
            .await?
            .into_response()),
        EmsData::EsimData { provider } => Ok(get_esim(provider, &body.client, &state.db).await?),
        EmsData::VpnData { quantity } => Ok(get_vpn(quantity, &body.client, &state.db)
            .await?
            .into_response()),
        EmsData::GetProviders => Ok(get_providers(&body.client, &state.db)
            .await?
            .into_response()),
    }
}

#[axum::debug_handler]
pub async fn vpn_uploader(
    State(state): State<EmsState>,
    Json(body): Json<TokenBody>,
) -> Result<impl IntoResponse, EmsError> {
    let mut new_tokens = vec![];

    println!("Attempting to upload VPN tokens.");
    println!("Body **** {:?}", body);

    for t in body.tokens.into_iter() {
        let entry = vpn_token::ActiveModel {
            id: ActiveValue::Set(uuid::Uuid::new_v4()),
            bot_id: ActiveValue::Set(body.bot_id.to_owned()),
            secret: ActiveValue::Set(t.secret),
            provider: ActiveValue::Set(t.provider),
            used: ActiveValue::Set(false),
            ..Default::default()
        };
        new_tokens.push(entry);
    }

    let count = new_tokens.len();

    if count > 0 {
        VpnToken::insert_many(new_tokens).exec(&state.db).await?;
    }

    let res = UploadedRes { uploaded: count };

    Ok((StatusCode::CREATED, Json(res)))
}

pub async fn esim_uploader(
    State(state): State<EmsState>,
    Json(body): Json<EsimBody>,
) -> Result<impl IntoResponse, EmsError> {
    let mut new_codes = vec![];

    println!("Attempting to upload eSIM codes.");
    println!("Body **** {:?}", body);
    
    for c in body.codes.into_iter() {
        let entry = esim::ActiveModel {
            id: ActiveValue::Set(uuid::Uuid::new_v4()),
            bot_id: ActiveValue::Set(body.bot_id.to_owned()),
            code: ActiveValue::Set(c.code),
            provider: ActiveValue::Set(c.provider),
            iccid: ActiveValue::Set(c.iccid),
            smdp_addr: ActiveValue::Set(c.smdp),
            used: ActiveValue::Set(false),
            ..Default::default()
        };
        new_codes.push(entry);
    }
    let count = new_codes.len();

    if count > 0 {
        Esim::insert_many(new_codes).exec(&state.db).await?;
    }

    let res = UploadedRes { uploaded: count };

    Ok((StatusCode::CREATED, Json(res)))
}

async fn get_vpn(
    quantity: u64,
    client: &EmsClient,
    db: &DatabaseConnection,
) -> Result<impl IntoResponse, anyhow::Error> {

    println!("Printing client: {:?}", client);
    println!("Printing quantity: {:?}", quantity);

    let tokens = VpnToken::find()
        .filter(vpn_token::Column::Used.eq(false))
        .filter(vpn_token::Column::BotId.eq(client.bot_id.to_owned()))
        .paginate(db, quantity)
        .fetch_and_next()
        .await?;

    println!("tokens: {:?}", tokens);

    // todo: need to update the returned results as Used.eq(true)
    // error handling: what to do when there's not enough tokens for the quantity they requested
    let resp = json!({
        "data": tokens
    });

    Ok((StatusCode::OK, Json(resp)))
}

async fn get_esim(
    provider: String,
    client: &EmsClient,
    db: &DatabaseConnection,
) -> Result<Response, anyhow::Error> {
    let esim = Esim::find()
        .filter(esim::Column::Used.eq(false))
        .filter(esim::Column::BotId.eq(client.bot_id.to_owned()))
        .filter(esim::Column::Provider.eq(provider))
        .one(db)
        .await?;

    if let Some(esim) = esim {
        let mut update: esim::ActiveModel = esim.into();
        update.used = Set(true);
        let update = update.update(db).await?;
        Ok((StatusCode::OK, Json(update)).into_response())
    } else {
        Ok((StatusCode::NOT_FOUND, ()).into_response())
    }
}

async fn get_providers(
    client: &EmsClient,
    db: &DatabaseConnection,
) -> Result<impl IntoResponse, anyhow::Error> {
    let providers: Vec<String> = Esim::find()
        .filter(esim::Column::BotId.eq(client.bot_id.to_owned()))
        .select_only()
        .column(esim::Column::Provider)
        .group_by(esim::Column::Provider)
        .into_tuple()
        .all(db)
        .await?;

    Ok((StatusCode::OK, Json(providers)))
}

async fn add_self_to_list(
    client: &EmsClient,
    db: &DatabaseConnection,
) -> Result<impl IntoResponse, anyhow::Error> {
    // find the list onto which the user wants to be added
    if let Some(_list) = List::find()
        .filter(list::Column::BotId.eq(client.bot_id.to_owned()))
        .one(db)
        .await?
    {}

    let model = list::ActiveModel {
        id: ActiveValue::Set(uuid::Uuid::new_v4()),
        bot_id: ActiveValue::Set(uuid::Uuid::parse_str(&client.bot_id)?),
        ..Default::default()
    };

    let entry = model.insert(db).await?;

    println!("Entry: {:?}", entry);

    Ok((StatusCode::OK, Json(entry)))
}

#[cfg(test)]
mod test_ems {
    use crate::UploadedRes;
    use crate::db::entities::esim;
    use crate::esim_uploader;
    use crate::handler;
    use crate::utils::get_test_server;
    use crate::vpn_uploader;
    use axum::http::StatusCode;
    use axum::{Router, routing::post};
    use serde_json::json;

    #[tokio::test]
    async fn it_should_upload_esims() {
        let app = Router::new().route("/esim_codes", post(esim_uploader));

        let server = get_test_server(app).await;
        let response: axum_test::TestResponse = server
            .post("/esim_codes")
            .json(&json!({
                "bot_id": "Unique Bot Id",
                "codes": [
                 {
                    "bot_id": "Unique Bot Id",
                    "provider": "eSIM provider",
                    "code": "activation code",
                    "iccid": "ICCID string",
                    "smdp": "smdp.address.com"
                 },
                 {
                    "bot_id": "Unique Bot Id",
                    "provider": "Ideal eSIM provider",
                    "code": "Activation code",
                    "iccid": "ICCID string",
                    "smdp": "smdp.address.com"
                 },
                 {
                    "bot_id": "Unique Bot Id",
                    "provider": "Super eSIM provider",
                    "code": "A different activation code",
                    "iccid": "ICCID string",
                    "smdp": "smdp.address.com"
                 },
                {
                    "bot_id": "Unique Bot Id",
                    "provider": "Super eSIM provider",
                    "code": "A different activation code",
                    "iccid": "ICCID string",
                    "smdp": "smdp.address.com"
                }
                ]
            }))
            .await;

        response.assert_status(StatusCode::CREATED);
        let json: UploadedRes = response.json();
        assert_eq!(json.uploaded, 4);
    }

    #[tokio::test]
    async fn it_should_get_providers() {
        let app = Router::new()
            .route("/esim_codes", post(esim_uploader))
            .route("/ems", post(handler));

        let server = get_test_server(app).await;

        let response = server
            .post("/ems")
            .json(&json!({
                 "client": {
                    "user_id": "user_id",
                    "channel_id": "channel_id",
                    "bot_id": "Unique Bot Id"
                },
                "function_id": "ems",
                "data": {
                    "method_id": "GetProviders",
                }
            }))
            .await;

        // println!("RESPONSE IN GETPROVIDERS **** {:?}", response);
        response.assert_status_ok();
    }

    #[tokio::test]
    async fn it_should_get_esim() {
        let app = Router::new()
            .route("/esim_codes", post(esim_uploader))
            .route("/ems", post(handler));

        let server = get_test_server(app).await;

        let response: axum_test::TestResponse = server
            .post("/ems")
            .json(&json!({
                "client": {
                    "user_id": "user_id",
                    "channel_id": "channel_id",
                    "bot_id": "Unique Bot Id"
                },
                "function_id": "ems",
                "data": {
                    "method_id": "EsimData",
                    "provider": "Super eSIM provider"
                }
            }))
            .await;

        response.assert_status_ok();
        // println!("GET eSIM RESPONSE *** {:?}", response);
        let esim_res: esim::Model = response.json();
        assert_eq!(esim_res.provider, "Super eSIM provider");
    }

    #[tokio::test]
    async fn it_should_upload_vpns() {
        let app = Router::new().route("/vpn_tokens", post(vpn_uploader));

        let server = get_test_server(app).await;

        let response: axum_test::TestResponse = server
            .post("/vpn_tokens")
            .json(&json!({
                "bot_id": "Unique Bot Id",
                "tokens": [
                    {
                        "bot_id": "Unique Bot Id",
                        "provider": "VPN provider",
                        "secret": "Secret VPN token"
                    },
                    {
                        "bot_id": "Unique Bot Id",
                        "provider": "Another VPN provider",
                        "secret": "Secret VPN token"
                    },
                    {
                        "bot_id": "Unique Bot Id",
                        "provider": "Another VPN provider",
                        "secret": "A secret VPN token"
                    }
                ]

            }))
            .await;

        response.assert_status(StatusCode::CREATED);
        let json: UploadedRes = response.json();
        assert_eq!(json.uploaded, 3)
    }
    #[tokio::test]
    async fn it_should_get_vpns() {
        let app = Router::new().route("/ems", post(handler));

        let server = get_test_server(app).await;

        let response: axum_test::TestResponse = server
            .post("/ems")
            .json(&json!({
                "client": {
                    "user_id": "user_id",
                    "channel_id": "channel_id",
                    "bot_id": "Unique Bot Id"
                },
                "function_id": "ems",
                "data": {
                    "method_id": "VpnData",
                    "quantity": 2,
                }
            }))
            .await;

        // println!("RESPONSE IN GET VPNS**** {:?}", response);
        response.assert_status_ok();
    }
}

#[tokio::main]
async fn main() {
    let server: Config = Figment::new()
        .merge(FileAdapter::wrap(Env::prefixed("EMS_")))
        .merge(Serialized::defaults(CliArgs::parse()))
        .extract()
        .unwrap();

    // logging
    tracing_subscriber::fmt()
        .with_max_level(server.verbose.log_level_filter().as_trace())
        .init();

    info!("Hello, world! It's me, the external memory service");
    debug!("This is a debugging message.");
    info!("This is the server: {:?}", server);

    db::migration::migrate(&server.db)
        .await
        .expect("Migration failed.");

    let db = Database::connect(&server.db)
        .await
        .expect("Failed to connect to database.");
    let state = EmsState { db };

    let address: SocketAddr = server.bind.parse().expect("Unable to parse address");
    let listener: TcpListener = TcpListener::bind(address)
        .await
        .expect("Unable to bind to address");
    let app = Router::new()
        .route("/ems", post(handler))
        .route("/vpn_tokens", post(vpn_uploader))
        .route("/esim_codes", post(esim_uploader))
        .with_state(state);

    axum::serve(listener, app.into_make_service())
        .await
        .expect("Unable to make service");
}
