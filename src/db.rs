use serde::{Deserialize, Serialize};
use sqlx::PgPool;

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
    id: &str,
    name: &str,
    palette: CommitteePalette,
    svg_icon: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r"
        INSERT INTO committee (id, name, foreground_color, background_color, highlight_color, svg_icon)
        VALUES ($1, $2, $3, $4, $5, $6)
        ",
        id,
        name,
        palette.foreground_color,
        palette.background_color,
        palette.highlight_color,
        svg_icon
    )
    .execute(db.pool())
    .await?;

    Ok(())
}

pub async fn delete_committee(db: &Db, id: &str) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r"
        DELETE FROM committee
        WHERE id = $1
        ",
        id
    )
    .execute(db.pool())
    .await?;

    Ok(())
}

pub struct CommitteePalette {
    pub foreground_color: String,
    pub background_color: String,
    pub highlight_color: String,
}

pub async fn update_committee(
    db: &Db,
    id: &str,
    name: &str,
    palette: CommitteePalette,
    svg_icon: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r"
        UPDATE committee
        SET name = $2,
            foreground_color = $3,
            background_color = $4,
            highlight_color = $5,
            svg_icon = $6
        WHERE id = $1
        ",
        id,
        name,
        palette.foreground_color,
        palette.background_color,
        palette.highlight_color,
        svg_icon,
    )
    .execute(db.pool())
    .await?;

    Ok(())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Committee {
    pub id: String,
    pub name: String,
    pub foreground_color: String,
    pub background_color: String,
    pub highlight_color: String,
    pub svg_icon: String,
}

pub async fn get_committee_by_id(db: &Db, id: &str) -> Result<Option<Committee>, sqlx::Error> {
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

pub async fn get_committee_icon(db: &Db, id: &str) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar!(
        r#"
        SELECT svg_icon
        FROM committee
        WHERE id = $1
        "#,
        id
    )
    .fetch_optional(db.pool())
    .await
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CommitteePaletteResponse {
    pub foreground_color: String,
    pub background_color: String,
    pub highlight_color: String,
}

pub async fn get_committee_palette(
    db: &Db,
    id: &str,
) -> Result<Option<CommitteePaletteResponse>, sqlx::Error> {
    sqlx::query_as!(
        CommitteePaletteResponse,
        r#"
        SELECT
               foreground_color,
               background_color,
               highlight_color
        FROM committee
        WHERE id = $1
        "#,
        id
    )
    .fetch_optional(db.pool())
    .await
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
    ids: &[String],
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

pub async fn get_committee_by_id_array_strict(
    db: &Db,
    ids: &[String],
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

    // Ensure all requested IDs are present
    if committees.len() != ids.len() {
        return Err(sqlx::Error::RowNotFound);
    }

    Ok(committees)
}
