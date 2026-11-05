use std::env;
mod auth;
mod cookies;
mod db;
mod hive;
mod oidc;

use actix_multipart::form::{MultipartForm, tempfile::TempFile, text::Text};
use actix_session::{SessionMiddleware, storage::CookieSessionStore};
use actix_web::{
    App, HttpResponse, HttpServer,
    cookie::Key,
    middleware,
    web::{self, Json, Path, Query, scope},
};
use actix_web_httpauth::extractors::bearer;
use askama::Template;
use futures::{StreamExt, TryStreamExt};
use jsonwebtoken::{DecodingKey, EncodingKey};
use serde::Deserialize;
use sqlx::postgres::PgPoolOptions;
use tracing::{debug, error, info};
use tracing_actix_web::TracingLogger;

use crate::{auth::AuthMiddleware, db::Committee, hive::HivePermission, oidc::OIDCClient};

#[derive(Debug, Deserialize)]
struct CommitteeByIdQuery {
    id: String,
}

#[derive(Debug, MultipartForm)]
struct NewCommitteeForm {
    pub id: Text<String>,
    pub name: Text<String>,
    #[multipart(rename = "foreground-color")]
    pub foreground_color: Text<String>,
    #[multipart(rename = "background-color")]
    pub background_color: Text<String>,
    #[multipart(rename = "highlight-color")]
    pub highlight_color: Text<String>,
    #[multipart(rename = "icon")]
    pub svg_file: TempFile,
}

#[actix_web::post("/committee/new")]
async fn new_committee(
    MultipartForm(form): MultipartForm<NewCommitteeForm>,
    db: web::Data<db::Db>,
) -> Result<HttpResponse, actix_web::Error> {
    let id = form.id.into_inner().trim().to_lowercase();
    let name = form.name.into_inner();
    let palette = db::CommitteePalette {
        foreground_color: form.foreground_color.into_inner().trim().to_uppercase(),
        background_color: form.background_color.into_inner().trim().to_uppercase(),
        highlight_color: form.highlight_color.into_inner().trim().to_uppercase(),
    };

    let file_name = form.svg_file.file_name.unwrap_or_default();
    let content_type = form.svg_file.content_type.map(|mime| mime.to_string());

    if !file_name.ends_with(".svg")
        && (content_type.as_deref() != Some("image/svg+xml")
            || content_type.as_deref() != Some("image/svg"))
    {
        return Ok(HttpResponse::BadRequest().body("Uploaded file must be an SVG."));
    }

    let svg_bytes = std::fs::read(form.svg_file.file.path())?;
    let svg_content = String::from_utf8_lossy(&svg_bytes);

    info!("Received form for: {} (id: {})", name, id);
    info!(
        "Colors: {}, {}, {}",
        palette.foreground_color, palette.background_color, palette.highlight_color
    );
    info!("File size: {} bytes", form.svg_file.size);

    db::create_committee(db.as_ref(), &id, &name, palette, &svg_content)
        .await
        .map_err(|e| {
            error!("Database error: {:?}", e);
            actix_web::error::ErrorInternalServerError("Database error")
        })?;

    info!("Created committee '{}' with id {}", name, id);

    Ok(HttpResponse::Ok().body("Committee created successfully"))
}

#[derive(Debug, MultipartForm)]
struct UpdateCommitteeForm {
    pub id: Text<String>,
    pub name: Text<String>,
    #[multipart(rename = "foreground-color")]
    pub foreground_color: Text<String>,
    #[multipart(rename = "background-color")]
    pub background_color: Text<String>,
    #[multipart(rename = "highlight-color")]
    pub highlight_color: Text<String>,
    #[multipart(rename = "icon")]
    pub svg_file: Option<TempFile>,
}

#[actix_web::post("/committee/update")]
async fn update_committee(
    MultipartForm(form): MultipartForm<UpdateCommitteeForm>,
    db: web::Data<db::Db>,
) -> Result<HttpResponse, actix_web::Error> {
    let id = form.id.into_inner();
    let name = form.name.into_inner();
    let palette = db::CommitteePalette {
        foreground_color: form.foreground_color.into_inner().trim().to_uppercase(),
        background_color: form.background_color.into_inner().trim().to_uppercase(),
        highlight_color: form.highlight_color.into_inner().trim().to_uppercase(),
    };

    let svg_content = if let Some(svg_file) = form.svg_file {
        let file_name = svg_file.file_name.unwrap_or_default();
        let content_type = svg_file.content_type.map(|mime| mime.to_string());

        if !file_name.ends_with(".svg")
            && (content_type.as_deref() != Some("image/svg+xml")
                || content_type.as_deref() != Some("image/svg"))
        {
            return Ok(HttpResponse::BadRequest().body("Uploaded file must be an SVG."));
        }

        let svg_bytes = std::fs::read(svg_file.file.path())?;
        String::from_utf8_lossy(&svg_bytes).into_owned()
    } else {
        // Keep existing icon
        let existing = db::get_committee_by_id(db.as_ref(), &id)
            .await
            .map_err(|e| {
                error!("Database error: {:?}", e);
                actix_web::error::ErrorInternalServerError("Database error")
            })?
            .ok_or_else(|| actix_web::error::ErrorNotFound("Committee not found"))?;
        existing.svg_icon
    };

    info!("Updating committee: {}", id);

    db::update_committee(db.as_ref(), &id, &name, palette, &svg_content)
        .await
        .map_err(|e| {
            error!("Database error: {:?}", e);
            actix_web::error::ErrorInternalServerError("Database error")
        })?;

    info!("Updated committee: {}", id);
    Ok(HttpResponse::Ok().body("Committee updated successfully"))
}

#[derive(Template)]
#[template(path = "delete.html")]
struct DeleteTemplate {
    card_id: String,
}

#[derive(Template)]
#[template(path = "edit.html")]
struct EditTemplate {
    card: db::Committee,
}

#[actix_web::post("/committee/edit/confirm")]
async fn edit_confirm(
    Query(query): Query<CommitteeEditQuery>,
    db: web::Data<db::Db>,
) -> HttpResponse {
    let committee_data = db::get_committee_by_id(db.as_ref(), &query.id)
        .await
        .expect("Failed to fetch committee");
    let template = EditTemplate {
        card: committee_data.expect("Committee not found"),
    };
    HttpResponse::Ok()
        .content_type("text/html")
        .body(template.render().unwrap())
}

#[derive(Debug, Deserialize)]
struct CommitteeEditQuery {
    id: String,
}

#[actix_web::post("/committee/delete/confirm")]
async fn delete_confirm(Query(query): Query<CommitteeDeleteQuery>) -> HttpResponse {
    let template = DeleteTemplate {
        card_id: query.id.clone(),
    };
    HttpResponse::Ok()
        .content_type("text/html")
        .body(template.render().unwrap())
}

#[actix_web::delete("/committee/delete")]
async fn delete_committee(
    Query(query): Query<CommitteeDeleteQuery>,
    db: web::Data<db::Db>,
) -> Result<HttpResponse, actix_web::Error> {
    let id = query.id;
    info!("Deleting committee with id {}", id);

    db::delete_committee(db.as_ref(), &id).await.map_err(|e| {
        error!("Database error: {:?}", e);
        actix_web::error::ErrorInternalServerError("Database error")
    })?;

    info!("Deleted committee with id {}", id);
    Ok(HttpResponse::Ok().body(format!("Deleted committee with id {}", id)))
}

#[derive(Debug, Deserialize)]
struct CommitteeDeleteQuery {
    id: String,
}

#[actix_web::post("/committee/id")]
async fn committee_by_id_single(
    Json(query): Json<CommitteeByIdQuery>,
    db: web::Data<db::Db>,
) -> Result<HttpResponse, actix_web::Error> {
    debug!("Fetching committee by id: {}", query.id);

    match db::get_committee_by_id(db.as_ref(), &query.id).await {
        Ok(Some(entry)) => Ok(HttpResponse::Ok().json(entry)),
        Ok(None) => Err(actix_web::error::ErrorNotFound("Committee not found")),
        Err(e) => {
            debug!("Database error: {:?}", e);
            Err(actix_web::error::ErrorInternalServerError("Database error"))
        }
    }
}

#[derive(Debug, Deserialize)]
struct CommitteeByIdsQuery {
    ids: Vec<String>,
}

#[actix_web::post("/committee/id/batch")]
async fn committee_by_id_array(
    Json(query): Json<CommitteeByIdsQuery>,
    db: web::Data<db::Db>,
) -> Result<HttpResponse, actix_web::Error> {
    debug!("Fetching committees by ids: {:?}", query.ids);

    match db::get_committee_by_id_array_strict(db.as_ref(), &query.ids).await {
        Ok(committees) => Ok(HttpResponse::Ok().json(committees)),
        Err(sqlx::Error::RowNotFound) => Err(actix_web::error::ErrorNotFound(
            "One or more committees not found",
        )),
        Err(e) => {
            debug!("Database error: {:?}", e);
            Err(actix_web::error::ErrorInternalServerError("Database error"))
        }
    }
}

#[derive(Debug, Deserialize)]
struct CommitteeIconQuery {
    id: String,
}

#[derive(Debug, Deserialize)]
struct CommitteeIconPath {
    id: String,
}

#[derive(Debug, Deserialize)]
struct CommitteePalettePath {
    id: String,
}

#[actix_web::get("/committee/{id}/icon")]
async fn committee_icon_get(
    path: Path<CommitteeIconPath>,
    db: web::Data<db::Db>,
) -> Result<HttpResponse, actix_web::Error> {
    debug!("Fetching icon for committee: {}", path.id);

    match db::get_committee_icon(db.as_ref(), &path.id).await {
        Ok(Some(svg)) => Ok(HttpResponse::Ok().content_type("image/svg+xml").body(svg)),
        Ok(None) => Err(actix_web::error::ErrorNotFound("Committee not found")),
        Err(e) => {
            debug!("Database error: {:?}", e);
            Err(actix_web::error::ErrorInternalServerError("Database error"))
        }
    }
}

#[actix_web::post("/committee/icon")]
async fn committee_icon(
    Json(query): Json<CommitteeIconQuery>,
    db: web::Data<db::Db>,
) -> Result<HttpResponse, actix_web::Error> {
    debug!("Fetching icon for committee: {}", query.id);

    match db::get_committee_icon(db.as_ref(), &query.id).await {
        Ok(Some(svg)) => Ok(HttpResponse::Ok().content_type("image/svg+xml").body(svg)),
        Ok(None) => Err(actix_web::error::ErrorNotFound("Committee not found")),
        Err(e) => {
            debug!("Database error: {:?}", e);
            Err(actix_web::error::ErrorInternalServerError("Database error"))
        }
    }
}

#[actix_web::get("/committee/{id}/palette")]
async fn committee_palette_get(
    path: Path<CommitteePalettePath>,
    db: web::Data<db::Db>,
) -> Result<HttpResponse, actix_web::Error> {
    debug!("Fetching palette for committee: {}", path.id);

    match db::get_committee_palette(db.as_ref(), &path.id).await {
        Ok(Some(palette)) => Ok(HttpResponse::Ok().json(palette)),
        Ok(None) => Err(actix_web::error::ErrorNotFound("Committee not found")),
        Err(e) => {
            debug!("Database error: {:?}", e);
            Err(actix_web::error::ErrorInternalServerError("Database error"))
        }
    }
}

#[actix_web::post("/committee/palette")]
async fn committee_palette(
    Json(query): Json<CommitteeByIdQuery>,
    db: web::Data<db::Db>,
) -> Result<HttpResponse, actix_web::Error> {
    debug!("Fetching palette for committee: {}", query.id);

    match db::get_committee_palette(db.as_ref(), &query.id).await {
        Ok(Some(palette)) => Ok(HttpResponse::Ok().json(palette)),
        Ok(None) => Err(actix_web::error::ErrorNotFound("Committee not found")),
        Err(e) => {
            debug!("Database error: {:?}", e);
            Err(actix_web::error::ErrorInternalServerError("Database error"))
        }
    }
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
    tracing_subscriber::fmt().init();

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
            .service(
                scope("/api")
                    .service(committee_by_id_single)
                    .service(committee_by_id_array)
                    .service(committee_icon_get)
                    .service(committee_icon)
                    .service(committee_palette_get)
                    .service(committee_palette)
                    .service(new_committee)
                    .service(update_committee)
                    .service(edit_confirm)
                    .service(delete_confirm)
                    .service(delete_committee),
            )
            // .wrap(AuthMiddleware::new(
            //     oidc_client.clone(),
            //     encoding_key.clone(),
            // ))
            .service(index)
            .service(actix_files::Files::new("/static", "./static"))
    })
    .bind(("0.0.0.0", port))?
    .run()
    .await
}
