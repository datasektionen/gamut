use actix_web::{
    HttpResponse,
    web::{self, Json},
};
use serde::{Deserialize, Serialize};
use tracing::{debug, error};

use crate::db;

#[derive(Debug, Deserialize, Serialize)]
pub struct CommitteeIcon {
    pub id: String,
    pub svg_icon: String,
}

#[actix_web::post("/icon")]
async fn committee_icon_array(
    db: web::Data<db::Db>,
    Json(array): web::Json<Vec<String>>,
) -> Result<HttpResponse, actix_web::Error> {
    debug!("Fetching icon for committee: {:?}", array);

    match db::get_committee_array_icon(db.as_ref(), &array).await {
        Ok(s) => Ok(HttpResponse::Ok().content_type("application/json").json(s)),
        Err(e) => {
            error!("Database error: {:?}", e);
            Err(actix_web::error::ErrorInternalServerError("Database error"))
        }
    }
}

#[actix_web::get("/{id}/icon")]
async fn committee_icon_single(
    id: web::Path<String>,
    db: web::Data<db::Db>,
) -> Result<HttpResponse, actix_web::Error> {
    debug!("Fetching icon for committee: {}", id);

    match db::get_committee_icon(db.as_ref(), &id).await {
        Ok(Some(svg)) => Ok(HttpResponse::Ok().content_type("image/svg+xml").body(svg)),
        Ok(None) => Err(actix_web::error::ErrorNotFound("Committee not found")),
        Err(e) => {
            error!("Database error: {:?}", e);
            Err(actix_web::error::ErrorInternalServerError("Database error"))
        }
    }
}

#[actix_web::post("/palette")]
async fn committee_array(
    Json(ids): Json<Vec<String>>,
    db: web::Data<db::Db>,
) -> Result<HttpResponse, actix_web::Error> {
    debug!("Fetching committees by ids: {:?}", ids);

    match db::get_committee_by_id_array(db.as_ref(), &ids).await {
        Ok(committees) => Ok(HttpResponse::Ok().json(committees)),
        Err(e) => {
            error!("Database error: {:?}", e);
            Err(actix_web::error::ErrorInternalServerError("Database error"))
        }
    }
}

#[actix_web::get("/{id}/palette")]
async fn committee_single(
    id: web::Path<String>,
    db: web::Data<db::Db>,
) -> Result<HttpResponse, actix_web::Error> {
    debug!("Fetching committee by id: {}", id);

    match db::get_committee_by_id(db.as_ref(), &id).await {
        Ok(Some(entry)) => Ok(HttpResponse::Ok().json(entry)),
        Ok(None) => Err(actix_web::error::ErrorNotFound("Committee not found")),
        Err(e) => {
            error!("Database error: {:?}", e);
            Err(actix_web::error::ErrorInternalServerError("Database error"))
        }
    }
}

#[actix_web::get("/list")]
async fn committee_list(db: web::Data<db::Db>) -> Result<HttpResponse, actix_web::Error> {
    let ids = db::get_all_committee_ids(db.as_ref()).await.map_err(|e| {
        error!("Database error: {:?}", e);
        actix_web::error::ErrorInternalServerError("Database error")
    })?;

    Ok(HttpResponse::Ok().json(ids))
}
