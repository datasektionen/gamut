use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Clone)]
pub struct Db {
    pool: PgPool,
}

impl Db {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }
}

pub async fn create_committee(
    db: &Db,
    name: &str,
    palette: CommitteePalette,
    svg_icon: &str,
) -> Result<Uuid, sqlx::Error> {
    let id = sqlx::query_scalar!(
        r"
        INSERT INTO committee (name, foreground_color, background_color, highlight_color, svg_icon)
        VALUES ($1, $2, $3, $4, $5)
        RETURNING id
        ",
        name,
        palette.foreground_color,
        palette.background_color,
        palette.highlight_color,
        svg_icon
    )
    .fetch_one(db.pool())
    .await?;

    Ok(id)
}

pub async fn delete_committee(db: &Db, id: Uuid) -> Result<Uuid, sqlx::Error> {
    let id = sqlx::query_scalar!(
        r"
        DELETE FROM committee
        WHERE id = $1
        RETURNING id
        ",
        id
    )
    .fetch_one(db.pool())
    .await?;

    Ok(id)
}

pub struct CommitteePalette {
    pub foreground_color: String,
    pub background_color: String,
    pub highlight_color: String,
}

pub async fn update_committee_palette(
    db: &Db,
    id: Uuid,
    palette: CommitteePalette,
) -> Result<Uuid, sqlx::Error> {
    let id = sqlx::query_scalar!(
        r"
        UPDATE committee
        SET foreground_color = $2,
            background_color = $3,
            highlight_color = $4
        WHERE id = $1
        RETURNING committee.id
        ",
        id,
        palette.foreground_color,
        palette.background_color,
        palette.highlight_color,
    )
    .fetch_one(db.pool())
    .await?;

    Ok(id)
}

pub async fn update_committee_icon(db: &Db, id: Uuid, svg: String) -> Result<Uuid, sqlx::Error> {
    let id = sqlx::query_scalar!(
        r"
        UPDATE committee
        SET svg_icon = $2
        WHERE id = $1
        RETURNING committee.id
        ",
        id,
        svg
    )
    .fetch_one(db.pool())
    .await?;

    Ok(id)
}

pub async fn update_committee(
    db: &Db,
    id: Uuid,
    name: &str,
    palette: CommitteePalette,
    svg_icon: &str,
) -> Result<Uuid, sqlx::Error> {
    let id = sqlx::query_scalar!(
        r"
        UPDATE committee
        SET name = $2,
            foreground_color = $3,
            background_color = $4,
            highlight_color = $5,
            svg_icon = $6
        WHERE id = $1
        RETURNING committee.id
        ",
        id,
        name,
        palette.foreground_color,
        palette.background_color,
        palette.highlight_color,
        svg_icon,
    )
    .fetch_one(db.pool())
    .await?;

    Ok(id)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Committee {
    pub id: Uuid,
    pub name: String,
    pub foreground_color: String,
    pub background_color: String,
    pub highlight_color: String,
    pub svg_icon: String,
}

pub async fn get_committee_by_id(db: &Db, id: Uuid) -> Result<Option<Committee>, sqlx::Error> {
    let committee = sqlx::query_as!(
        Committee,
        r#"
        SELECT
               id,
               name,
               foreground_color,
               background_color,
               highlight_color,
               svg_icon
        FROM committee
        WHERE id = $1
        "#,
        id
    )
    .fetch_optional(db.pool())
    .await?;

    Ok(committee)
}

pub async fn get_all_committees(db: &Db) -> Result<Vec<Committee>, sqlx::Error> {
    let committees = sqlx::query_as!(
        Committee,
        r#"
        SELECT
               id,
               name,
               foreground_color,
               background_color,
               highlight_color,
               svg_icon
        FROM committee
        "#
    )
    .fetch_all(db.pool())
    .await?;

    Ok(committees)
}

pub async fn get_committee_by_id_array(
    db: &Db,
    ids: &[Uuid],
) -> Result<Vec<Committee>, sqlx::Error> {
    let committees = sqlx::query_as!(
        Committee,
        r#"
        SELECT
               id,
               name,
               foreground_color,
               background_color,
               highlight_color,
               svg_icon
        FROM committee
        WHERE id = ANY($1)
        "#,
        ids
    )
    .fetch_all(db.pool())
    .await?;

    Ok(committees)
}

pub async fn get_committee_by_name(db: &Db, name: &str) -> Result<Option<Committee>, sqlx::Error> {
    let committee = sqlx::query_as!(
        Committee,
        r#"
        SELECT
               id,
               name,
               foreground_color,
               background_color,
               highlight_color,
               svg_icon
        FROM committee
        WHERE name = $1
        "#,
        name
    )
    .fetch_optional(db.pool())
    .await?;

    Ok(committee)
}

pub async fn get_committee_by_name_array(
    db: &Db,
    name: &[String],
) -> Result<Vec<Committee>, sqlx::Error> {
    let committees = sqlx::query_as!(
        Committee,
        r#"
        SELECT
               id,
               name,
               foreground_color,
               background_color,
               highlight_color,
               svg_icon
        FROM committee
        WHERE name = ANY($1)
        "#,
        name
    )
    .fetch_all(db.pool())
    .await?;

    Ok(committees)
}
