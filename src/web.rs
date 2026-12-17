use actix_multipart::form::{MultipartForm, tempfile::TempFile, text::Text};
use actix_session::{Session, SessionExt};
use actix_web::{
    HttpResponse, Result,
    dev::{Service, ServiceRequest, ServiceResponse, Transform, forward_ready},
    error::{
        ErrorBadRequest, ErrorConflict, ErrorForbidden, ErrorInternalServerError, ErrorNotFound,
    },
    http::Method,
    web::{Data, Html, Path},
};
use askama::Template;
use std::future::{Ready, ready};
use tracing::{error, info};

use crate::{
    auth::LocalBoxFuture,
    db::{self, Committee, CommitteePalette, Db},
    hive::HivePermission,
};

struct User {
    kth_id: String,
    permissions: Vec<HivePermission>,
}

impl User {
    pub fn is_admin(&self) -> bool {
        self.permissions.iter().any(|x| x.id == "admin")
    }

    pub fn can_edit(&self, id: &str) -> bool {
        self.is_admin()
            || self
                .permissions
                .iter()
                .any(|p| p.id == "edit" && p.scope.as_deref() == Some(id))
    }
}

#[derive(Template)]
#[template(path = "index.html")]
struct IndexTemplate {
    cards: Vec<Committee>,
    user: User,
}

#[derive(Template)]
#[template(path = "card.html")]
struct CardTemplate {
    card: Committee,
    user: User,
}

fn session_user(session: &Session) -> User {
    User {
        kth_id: session
            .get("kth-id")
            .map_err(|_| ErrorInternalServerError("session error"))
            .ok()
            .flatten()
            .unwrap_or_else(|| String::from("??")),
        permissions: session
            .get::<Vec<HivePermission>>("permissions")
            .ok()
            .flatten()
            .unwrap_or_default(),
    }
}

/// Used for both creating and editing, an empty `card.id` means create.
#[derive(Template)]
#[template(path = "form.html")]
struct FormTemplate {
    card: Committee,
}

#[derive(Template)]
#[template(path = "delete.html")]
struct DeleteTemplate {
    card: Committee,
}

#[derive(MultipartForm)]
struct CommitteeForm {
    id: Text<String>,
    name: Text<String>,
    #[multipart(rename = "foreground-color")]
    foreground_color: Text<String>,
    #[multipart(rename = "background-color")]
    background_color: Text<String>,
    #[multipart(rename = "highlight-color")]
    highlight_color: Text<String>,
    icon: Option<TempFile>,
}

impl CommitteeForm {
    fn palette(&self) -> CommitteePalette {
        CommitteePalette {
            foreground_color: self.foreground_color.trim().to_uppercase(),
            background_color: self.background_color.trim().to_uppercase(),
            highlight_color: self.highlight_color.trim().to_uppercase(),
        }
    }

    /// Browsers submit an empty file when none is selected, which counts as no icon.
    fn svg(&self) -> Result<Option<String>> {
        let Some(icon) = self.icon.as_ref().filter(|icon| icon.size > 0) else {
            return Ok(None);
        };
        std::fs::read_to_string(icon.file.path())
            .ok()
            .filter(|svg| svg.contains("<svg"))
            .map(Some)
            .ok_or_else(|| ErrorBadRequest("Icon must be an SVG"))
    }
}

fn html(template: impl Template) -> Result<Html> {
    template
        .render()
        .map(Html::new)
        .map_err(ErrorInternalServerError)
}

fn db_error(e: sqlx::Error) -> actix_web::Error {
    match e.as_database_error() {
        Some(e) if e.is_unique_violation() => ErrorConflict("ID is already in use"),
        Some(e) if e.is_check_violation() => ErrorBadRequest("Invalid name or color"),
        _ => {
            error!("Database error: {e:?}");
            ErrorInternalServerError("Database error")
        }
    }
}

async fn find_committee(db: &Db, id: &str) -> Result<Committee> {
    db::get_committee_by_id(db, id)
        .await
        .map_err(db_error)?
        .ok_or_else(|| ErrorNotFound("Committee not found"))
}

/// The committee id a web request targets, taken from the path. `None` for the
/// create endpoints, which have no existing committee yet.
fn target_committee_id(req: &ServiceRequest) -> Option<&str> {
    let segs: Vec<&str> = req.path().split('/').filter(|s| !s.is_empty()).collect();
    match segs.as_slice() {
        ["web", id, "edit" | "delete"] => Some(id),
        ["web", id] if req.method() == Method::DELETE => Some(id),
        _ => None,
    }
}

/// Allows a request only if the session user has the `edit` permission scoped
/// to the targeted committee, an unscoped `edit` permission (for creating), or
/// `admin`.
pub struct EditPermissionMiddleware;

impl<S, B> Transform<S, ServiceRequest> for EditPermissionMiddleware
where
    S: Service<ServiceRequest, Response = ServiceResponse<B>, Error = actix_web::Error> + 'static,
    S::Future: 'static,
    B: 'static,
{
    type Response = ServiceResponse<B>;
    type Error = actix_web::Error;
    type Transform = InnerEditPermission<S>;
    type InitError = ();
    type Future = Ready<Result<Self::Transform, Self::InitError>>;

    fn new_transform(&self, service: S) -> Self::Future {
        ready(Ok(InnerEditPermission { service }))
    }
}

pub struct InnerEditPermission<S> {
    service: S,
}

impl<S, B> Service<ServiceRequest> for InnerEditPermission<S>
where
    S: Service<ServiceRequest, Response = ServiceResponse<B>, Error = actix_web::Error>,
    S::Future: 'static,
    B: 'static,
{
    type Response = ServiceResponse<B>;
    type Error = actix_web::Error;
    type Future = LocalBoxFuture<Result<Self::Response, Self::Error>>;

    forward_ready!(service);

    fn call(&self, req: ServiceRequest) -> Self::Future {
        let target = target_committee_id(&req);

        let permissions = req
            .get_session()
            .get::<Vec<HivePermission>>("permissions")
            .ok()
            .flatten()
            .unwrap_or_default();

        let allowed = permissions.iter().any(|p| {
            p.id == "admin"
                || (p.id == "edit"
                    && match target {
                        Some(id) => p.scope.as_deref() == Some(id),
                        None => p.scope.is_none(),
                    })
        });

        if !allowed {
            return Box::pin(ready(Err(ErrorForbidden(
                "You do not have permission to edit this committee",
            ))));
        }

        let res = self.service.call(req);
        Box::pin(res)
    }
}

#[actix_web::get("/")]
async fn index(db: Data<Db>, session: Session) -> Result<Html> {
    html(IndexTemplate {
        cards: db::get_all_committees(&db).await.map_err(db_error)?,
        user: session_user(&session),
    })
}

#[actix_web::get("/new")]
async fn new_form() -> Result<Html> {
    html(FormTemplate {
        card: Committee::default(),
    })
}

#[actix_web::post("/new")]
async fn new_committee(
    MultipartForm(form): MultipartForm<CommitteeForm>,
    db: Data<Db>,
    session: Session,
) -> Result<Html> {
    let id = form.id.trim();
    // The id is used in URLs and CSS selectors
    if id.is_empty()
        || !id
            .chars()
            .all(|c| matches!(c, 'a'..='z' | '0'..='9' | '-' | '_'))
    {
        return Err(ErrorBadRequest("ID may only contain a-z, 0-9, - and _"));
    }
    let svg = form
        .svg()?
        .ok_or_else(|| ErrorBadRequest("Icon is required"))?;

    let card = db::create_committee(&db, id, form.name.trim(), form.palette(), &svg)
        .await
        .map_err(db_error)?;

    info!("Created committee {id}");
    html(CardTemplate {
        card,
        user: session_user(&session),
    })
}

#[actix_web::get("/{id}/edit")]
async fn edit_form(id: Path<String>, db: Data<Db>) -> Result<Html> {
    html(FormTemplate {
        card: find_committee(&db, &id).await?,
    })
}

#[actix_web::post("/{id}/edit")]
async fn edit_committee(
    MultipartForm(form): MultipartForm<CommitteeForm>,
    id: Path<String>,
    db: Data<Db>,
    session: Session,
) -> Result<Html> {
    let svg = form.svg()?;
    let card = db::update_committee(&db, &id, form.name.trim(), form.palette(), svg.as_deref())
        .await
        .map_err(db_error)?
        .ok_or_else(|| ErrorNotFound("Committee not found"))?;

    info!("Updated committee {}", card.id);
    html(CardTemplate {
        card,
        user: session_user(&session),
    })
}

#[actix_web::get("/{id}/delete")]
async fn delete_form(id: Path<String>, db: Data<Db>) -> Result<Html> {
    html(DeleteTemplate {
        card: find_committee(&db, &id).await?,
    })
}

#[actix_web::delete("/{id}")]
async fn delete_committee(id: Path<String>, db: Data<Db>) -> Result<HttpResponse> {
    db::delete_committee(&db, &id).await.map_err(db_error)?;

    info!("Deleted committee {id}");
    Ok(HttpResponse::Ok().finish())
}
