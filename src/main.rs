use std::env;
mod api;
mod auth;
mod cookies;
mod db;
mod hive;
mod oidc;
mod web;

use actix_cors::Cors;
use actix_session::{SessionMiddleware, storage::CookieSessionStore};
use actix_web::{
    App, HttpServer, cookie,
    middleware::Compress,
    web::{Data, scope},
};
use actix_web_httpauth::middleware::HttpAuthentication;
use jsonwebtoken::{DecodingKey, EncodingKey};
use sqlx::postgres::PgPoolOptions;
use tracing_actix_web::TracingLogger;

use crate::{
    api::{
        committee_array, committee_icon_array, committee_icon_single, committee_list,
        committee_single,
    },
    web::{
        delete_committee, delete_form, edit_committee, edit_form, index, new_committee, new_form,
    },
};

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    tracing_subscriber::fmt().init();

    let port = env::var("PORT")
        .expect("PORT to exist")
        .parse::<u16>()
        .expect("PORT to be a valid u16");

    let db = Data::new(db::Db::new(
        PgPoolOptions::new()
            .connect(&env::var("DATABASE_URL").expect("DATABASE_URL to exist"))
            .await
            .expect("Expected to connect to database"),
    ));

    sqlx::migrate!("./migrations")
        .run(db.get_ref().pool())
        .await
        .expect("migrations to run");

    let app_secret = env::var("APP_SECRET").expect("APP_SECRET to exist");
    let app_secret = app_secret.as_bytes();
    let encoding_key = Data::new(EncodingKey::from_secret(app_secret));
    let decoding_key = Data::new(DecodingKey::from_secret(app_secret));
    let cookie_key = cookie::Key::derive_from(app_secret);

    let oidc_client = Data::new(
        oidc::OIDCClient::new()
            .await
            .expect("Expected to create OIDC client"),
    );

    let hive = Data::new(hive::HiveClient::new(
        hive::HiveConfig::init().expect("Expected to initialize Hive client"),
    ));

    HttpServer::new(move || {
        App::new()
            .wrap(Cors::permissive())
            .app_data(db.clone())
            .app_data(decoding_key.clone())
            .app_data(oidc_client.clone())
            .app_data(hive.clone())
            .wrap(TracingLogger::default())
            .service(actix_files::Files::new("/static", "./static"))
            .service(
                scope("/auth")
                    .wrap(
                        SessionMiddleware::builder(
                            CookieSessionStore::default(),
                            cookie_key.clone(),
                        )
                        .cookie_name("auth_token".to_string())
                        .build(),
                    )
                    .service(auth::callback),
            )
            .service(
                scope("/api")
                    .wrap(HttpAuthentication::bearer(hive::validate_api_token))
                    .service(
                        scope("/committee")
                            .service(committee_list)
                            .service(
                                scope("/array")
                                    .service(committee_array)
                                    .service(committee_icon_array),
                            )
                            .service(committee_single)
                            .service(committee_icon_single),
                    ),
            )
            .service(
                scope("")
                    .wrap(auth::AuthMiddleware {
                        encoding_key: encoding_key.clone(),
                        oidc: oidc_client.clone(),
                    })
                    .wrap(
                        SessionMiddleware::builder(
                            CookieSessionStore::default(),
                            cookie_key.clone(),
                        )
                        .cookie_name("auth_token".to_string())
                        .build(),
                    )
                    .service(
                        scope("/web")
                            .wrap(web::EditPermissionMiddleware)
                            .service(new_form)
                            .service(new_committee)
                            .service(edit_form)
                            .service(edit_committee)
                            .service(delete_form)
                            .service(delete_committee),
                    )
                    .service(index),
            )
    })
    .bind(("0.0.0.0", port))?
    .run()
    .await
}
