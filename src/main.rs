use std::env;
mod auth;
mod cookies;
mod db;
mod hive;
mod oidc;

use actix_session::{SessionMiddleware, storage::CookieSessionStore};
use actix_web::{
    App, HttpResponse, HttpServer,
    cookie::Key,
    middleware,
    web::{self, Query, scope},
};
use actix_web_httpauth::extractors::bearer;
use askama::Template;
use jsonwebtoken::{DecodingKey, EncodingKey};
use serde::{Deserialize, Serialize};
use sqlx::postgres::PgPoolOptions;
use tracing::{debug, error};
use tracing_actix_web::TracingLogger;
use tracing_subscriber::EnvFilter;

use crate::{auth::AuthMiddleware, db::Committee, hive::HivePermission, oidc::OIDCClient};

#[derive(Debug, Clone, Serialize, Deserialize)]
enum QueryFormat {
    Single,
    Array,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommitteeQuery {
    format: Option<QueryFormat>,
    name: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
enum CommitteeResponse {
    Single(db::Committee),
    Array(Vec<db::Committee>),
}

#[actix_web::get("/committee/name")]
async fn committee(
    Query(query): Query<CommitteeQuery>,
    db: web::Data<db::Db>,
    hive: web::Data<hive::HiveClient>,
    // token: bearer::BearerAuth,
) -> Result<HttpResponse, actix_web::Error> {
    // hive.check_perm(token.token(), "get").await.map_err(|e| {
    //     error!("Hive permission check failed: {:?}", e);
    //     actix_web::error::ErrorInternalServerError("Hive permission check failed")
    // })?;

    let names = query.name.as_slice();
    let format = query.format.unwrap_or(QueryFormat::Single);

    let res = match format {
        QueryFormat::Single => {
            let name = names.first().ok_or_else(|| {
                actix_web::error::ErrorBadRequest("Missing committee name for single format")
            })?;
            debug!("Single format requested for committee: {}", &name);
            match db::get_committee_by_name(db.as_ref(), name).await {
                Ok(Some(committee)) => Ok(CommitteeResponse::Single(committee)),
                Ok(None) => Err(actix_web::error::ErrorNotFound("Committee not found")),
                Err(e) => {
                    debug!("Database error: {:?}", e);
                    Err(actix_web::error::ErrorInternalServerError("Database error"))
                }
            }
        }
        QueryFormat::Array => {
            debug!("Array format requested for committee: {:?}", names);
            match db::get_committee_by_name_array(db.as_ref(), names).await {
                Ok(committees) => Ok(CommitteeResponse::Array(committees)),
                Err(e) => {
                    debug!("Database error: {:?}", e);
                    Err(actix_web::error::ErrorInternalServerError("Database error"))
                }
            }
        }
    };

    res.map(|r| HttpResponse::Ok().json(r))
}

struct User {
    kth_id: String,
    permissions: Vec<HivePermission>,
}

impl User {
    pub fn is_admin(&self) -> bool {
        self.permissions.iter().any(|x| x.id == "admin")
    }
}

#[derive(Template)]
#[template(path = "index.html")]
struct IndexTemplate {
    cards: Vec<Committee>,
    user: User,
}

#[actix_web::get("/")]
async fn index(
    db: web::Data<db::Db>,
    // hive: web::Data<hive::HiveClient>,
    // token: bearer::BearerAuth,
) -> Result<HttpResponse, actix_web::Error> {
    // let is_admin = hive.check_perm(token.token(), "admin").await.map_err(|e| {
    //     error!("Hive permission check failed: {:?}", e);
    //     actix_web::error::ErrorInternalServerError("Hive permission check failed")
    // })?;

    let committees = match true {
        true => db::get_all_committees(db.as_ref()).await.map_err(|e| {
            error!("Database error: {:?}", e);
            actix_web::error::ErrorInternalServerError("Database error")
        })?,
        false => db::get_committee_by_name_array(&db, &["Karon".to_string()])
            .await
            .map_err(|e| {
                error!("Database error: {:?}", e);
                actix_web::error::ErrorInternalServerError("Database error")
            })?,
    };

    let template = IndexTemplate {
        cards: committees,
        user: User {
            kth_id: "osen".to_string(),
            permissions: vec![HivePermission {
                id: "admin".to_string(),
                scope: None,
            }],
        },
    };
    let rendered = template.render().unwrap();
    Ok(HttpResponse::Ok().content_type("text/html").body(rendered))
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::default())
        .init();

    let port = env::var("PORT")
        .expect("PORT to exist")
        .parse::<u16>()
        .expect("PORT to be a valid u16");

    let db = web::Data::new(db::Db::new(
        PgPoolOptions::new()
            .connect(&env::var("DATABASE_URL").expect("DATABASE_URL to exist"))
            .await
            .expect("Expected to connect to database"),
    ));

    sqlx::migrate!("./migrations")
        .run(db.get_ref().pool())
        .await
        .expect("migrations to run");

    let decoding_key = web::Data::new(DecodingKey::from_secret(
        env::var("APP_SECRET")
            .expect("APP_SECRET to be set")
            .as_bytes(),
    ));
    let encoding_key = web::Data::new(EncodingKey::from_secret(
        env::var("APP_SECRET")
            .expect("APP_SECRET to be set")
            .as_bytes(),
    ));
    let oidc_client = web::Data::new(OIDCClient::new().await.unwrap());

    let hive = web::Data::new(hive::HiveClient::new(
        hive::HiveConfig::init().expect("Expected to init HiveConfig"),
    ));
    HttpServer::new(move || {
        App::new()
            // .wrap(
            //     SessionMiddleware::builder(
            //         CookieSessionStore::default(),
            //         Key::derive_from(
            //             env::var("APP_SECRET")
            //                 .expect("APP_SECRET to be set")
            //                 .as_bytes(),
            //         ),
            //     )
            //     .cookie_name(String::from("auth_token"))
            //     .build(),
            // )
            .app_data(decoding_key.clone())
            .app_data(oidc_client.clone())
            .app_data(db.clone())
            .app_data(hive.clone())
            .wrap(TracingLogger::default())
            .service(scope("auth").service(auth::callback))
            .service(scope("/api").service(committee))
            // .wrap(AuthMiddleware::new(
            //     oidc_client.clone(),
            //     encoding_key.clone(),
            // ))
            .wrap(middleware::Compress::default())
            .service(index)
            .service(actix_files::Files::new("/static", "./static"))
    })
    .bind(("0.0.0.0", port))?
    .run()
    .await
}
