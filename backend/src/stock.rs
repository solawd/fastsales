use std::collections::HashMap;
use std::str::FromStr;

use axum::{
    extract::{Extension, Path, Query, State},
    http::StatusCode,
    Json,
};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use sqlx::postgres::{PgRow, Postgres};
use sqlx::{PgPool, Row, Transaction};
use uuid::Uuid;

use shared::models::{
    Location, LocationInput, LocationType, StaffRole, StockAdjustmentDirection,
    StockAdjustmentInput, StockItemInput, StockLevel, StockMovement, StockMovementItem,
    StockMovementParams, StockTransferInput,
};

use crate::auth::Claims;
use crate::AppState;

#[derive(Clone, Debug)]
pub struct ActorContext {
    pub staff_id: Uuid,
    pub staff_name: String,
    pub location_id: Uuid,
    pub location_name: String,
}

#[derive(Clone, Debug)]
pub struct StockRow {
    pub location_id: Uuid,
    pub product_id: Uuid,
    pub product_name: String,
    pub quantity: i64,
}

pub fn require_admin(claims: &Claims) -> Result<(), StatusCode> {
    let is_admin = StaffRole::from_str(&claims.role)
        .map(|role| role.is_admin())
        .unwrap_or(false);
    if is_admin {
        Ok(())
    } else {
        Err(StatusCode::FORBIDDEN)
    }
}

pub fn map_db_err(err: sqlx::Error) -> StatusCode {
    match err {
        sqlx::Error::RowNotFound => StatusCode::NOT_FOUND,
        sqlx::Error::Database(db) if db.code().as_deref() == Some("23505") => {
            StatusCode::CONFLICT
        }
        _ => {
            eprintln!("stock database error: {err}");
            StatusCode::INTERNAL_SERVER_ERROR
        }
    }
}

async fn fetch_location(pool: &PgPool, id: Uuid) -> Result<Option<(String, bool)>, StatusCode> {
    let row = sqlx::query("SELECT name, is_active FROM locations WHERE id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(map_db_err)?;
    Ok(row.map(|row| (row.get("name"), row.get("is_active"))))
}

async fn default_location(pool: &PgPool) -> Result<(Uuid, String), StatusCode> {
    let row = sqlx::query(
        "SELECT id, name FROM locations WHERE is_active ORDER BY created_at ASC, id ASC LIMIT 1",
    )
    .fetch_optional(pool)
    .await
    .map_err(map_db_err)?
    .ok_or(StatusCode::CONFLICT)?;
    Ok((row.get("id"), row.get("name")))
}

pub async fn resolve_actor(pool: &PgPool, claims: &Claims) -> Result<ActorContext, StatusCode> {
    let staff_id = Uuid::parse_str(&claims.sub).map_err(|_| StatusCode::UNAUTHORIZED)?;
    resolve_actor_for_staff(pool, staff_id).await
}

pub async fn resolve_actor_for_staff(
    pool: &PgPool,
    staff_id: Uuid,
) -> Result<ActorContext, StatusCode> {
    let row = sqlx::query(
        "SELECT TRIM(first_name || ' ' || last_name) AS staff_name, location_id \
         FROM staff WHERE id = $1",
    )
    .bind(staff_id)
    .fetch_optional(pool)
    .await
    .map_err(map_db_err)?
    .ok_or(StatusCode::UNAUTHORIZED)?;

    let staff_name: String = row.get("staff_name");
    let mut location_id: Option<Uuid> = row.get("location_id");
    let mut location_name: Option<String> = None;

    if let Some(location) = location_id {
        match fetch_location(pool, location).await? {
            Some((name, true)) => location_name = Some(name),
            _ => location_id = None,
        }
    }

    if location_id.is_none() {
        let (id, name) = default_location(pool).await?;
        location_id = Some(id);
        location_name = Some(name);
    }

    let location_id = location_id.ok_or(StatusCode::CONFLICT)?;
    Ok(ActorContext {
        staff_id,
        staff_name,
        location_id,
        location_name: location_name.unwrap_or_default(),
    })
}

fn aggregate_items(items: &[StockItemInput]) -> Result<Vec<(Uuid, i64)>, StatusCode> {
    if items.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut totals: HashMap<Uuid, i64> = HashMap::new();
    for item in items {
        if item.quantity <= 0 {
            return Err(StatusCode::BAD_REQUEST);
        }
        *totals.entry(item.product_id).or_default() += item.quantity;
    }
    let mut result: Vec<(Uuid, i64)> = totals.into_iter().collect();
    result.sort_by_key(|(id, _)| *id);
    Ok(result)
}

async fn ensure_stock_rows(
    tx: &mut Transaction<'_, Postgres>,
    location_id: Uuid,
    product_ids: &[Uuid],
) -> Result<(), StatusCode> {
    sqlx::query(
        "INSERT INTO stock_levels (location_id, product_id, quantity) \
         SELECT $1, p.id, 0 FROM products p \
         WHERE p.id = ANY($2) AND p.product_type = 'physical_good' \
         ON CONFLICT (location_id, product_id) DO NOTHING",
    )
    .bind(location_id)
    .bind(product_ids.to_vec())
    .execute(&mut **tx)
    .await
    .map_err(map_db_err)?;
    Ok(())
}

async fn validate_physical_products(
    tx: &mut Transaction<'_, Postgres>,
    product_ids: &[Uuid],
) -> Result<(), StatusCode> {
    let rows = sqlx::query("SELECT id, product_type FROM products WHERE id = ANY($1)")
        .bind(product_ids.to_vec())
        .fetch_all(&mut **tx)
        .await
        .map_err(map_db_err)?;

    if rows.len() != product_ids.len() {
        return Err(StatusCode::BAD_REQUEST);
    }
    if rows.iter().any(|row| row.get::<String, _>("product_type") != "physical_good") {
        return Err(StatusCode::BAD_REQUEST);
    }
    Ok(())
}

/// Ensures rows exist and locks one location's stock rows in product-id order.
pub async fn lock_levels(
    tx: &mut Transaction<'_, Postgres>,
    location_id: Uuid,
    product_ids: &[Uuid],
) -> Result<Vec<StockRow>, StatusCode> {
    if product_ids.is_empty() {
        return Ok(Vec::new());
    }
    ensure_stock_rows(tx, location_id, product_ids).await?;
    let rows = sqlx::query(
        "SELECT sl.product_id, p.name, sl.quantity \
         FROM stock_levels sl \
         JOIN products p ON p.id = sl.product_id \
         WHERE sl.location_id = $1 AND sl.product_id = ANY($2) \
         ORDER BY sl.product_id \
         FOR UPDATE OF sl",
    )
    .bind(location_id)
    .bind(product_ids.to_vec())
    .fetch_all(&mut **tx)
    .await
    .map_err(map_db_err)?;

    Ok(rows
        .into_iter()
        .map(|row| StockRow {
            location_id,
            product_id: row.get("product_id"),
            product_name: row.get("name"),
            quantity: row.get("quantity"),
        })
        .collect())
}

pub async fn physical_product_ids(
    tx: &mut Transaction<'_, Postgres>,
    product_ids: &[Uuid],
) -> Result<Vec<Uuid>, StatusCode> {
    if product_ids.is_empty() {
        return Ok(Vec::new());
    }
    let rows = sqlx::query("SELECT id, product_type FROM products WHERE id = ANY($1)")
        .bind(product_ids.to_vec())
        .fetch_all(&mut **tx)
        .await
        .map_err(map_db_err)?;
    if rows.len() != product_ids.len() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut physical: Vec<Uuid> = rows
        .into_iter()
        .filter(|row| row.get::<String, _>("product_type") == "physical_good")
        .map(|row| row.get("id"))
        .collect();
    physical.sort();
    Ok(physical)
}

/// Adjusts stock after the rows have been locked in a deterministic order.
pub async fn apply_delta(
    tx: &mut Transaction<'_, Postgres>,
    location_id: Uuid,
    product_id: Uuid,
    delta: i64,
) -> Result<(), StatusCode> {
    let result = sqlx::query(
        "UPDATE stock_levels SET quantity = quantity + $1 \
         WHERE location_id = $2 AND product_id = $3 AND quantity + $1 >= 0",
    )
    .bind(delta)
    .bind(location_id)
    .bind(product_id)
    .execute(&mut **tx)
    .await
    .map_err(map_db_err)?;
    if result.rows_affected() == 0 {
        return Err(StatusCode::CONFLICT);
    }
    Ok(())
}

pub async fn add_stock(
    tx: &mut Transaction<'_, Postgres>,
    location_id: Uuid,
    product_id: Uuid,
    quantity: i64,
) -> Result<(), StatusCode> {
    sqlx::query(
        "INSERT INTO stock_levels (location_id, product_id, quantity) VALUES ($1, $2, $3) \
         ON CONFLICT (location_id, product_id) \
         DO UPDATE SET quantity = stock_levels.quantity + EXCLUDED.quantity",
    )
    .bind(location_id)
    .bind(product_id)
    .bind(quantity)
    .execute(&mut **tx)
    .await
    .map_err(map_db_err)?;
    Ok(())
}

pub async fn record_movement(
    tx: &mut Transaction<'_, Postgres>,
    movement_type: &str,
    reason: &str,
    actor: &ActorContext,
    from_location_id: Option<Uuid>,
    to_location_id: Option<Uuid>,
    sale_id: Option<Uuid>,
    items: &[(Uuid, String, i64)],
) -> Result<Uuid, StatusCode> {
    if reason.trim().is_empty() || items.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let movement_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO stock_movements \
         (id, movement_type, reason, performed_by, performed_by_name, from_location_id, to_location_id, sale_id) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(movement_id)
    .bind(movement_type)
    .bind(reason.trim())
    .bind(actor.staff_id)
    .bind(&actor.staff_name)
    .bind(from_location_id)
    .bind(to_location_id)
    .bind(sale_id)
    .execute(&mut **tx)
    .await
    .map_err(map_db_err)?;

    for (product_id, product_name, quantity) in items {
        sqlx::query(
            "INSERT INTO stock_movement_items (id, movement_id, product_id, product_name, quantity) \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(Uuid::new_v4())
        .bind(movement_id)
        .bind(*product_id)
        .bind(product_name)
        .bind(*quantity)
        .execute(&mut **tx)
        .await
        .map_err(map_db_err)?;
    }

    Ok(movement_id)
}

fn location_from_row(row: &PgRow) -> Result<Location, StatusCode> {
    let location_type: String = row.get("location_type");
    Ok(Location {
        id: row.get("id"),
        name: row.get("name"),
        code: row.get("code"),
        location_type: LocationType::from_str(&location_type)
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        address: row.get("address"),
        is_active: row.get("is_active"),
    })
}

#[utoipa::path(
    get,
    path = "/api/locations",
    tag = "Locations",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "List shops and warehouses", body = [Location]))
)]
pub async fn list_locations(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
) -> Result<Json<Vec<Location>>, StatusCode> {
    require_admin(&claims)?;
    let rows = sqlx::query(
        "SELECT id, name, code, location_type, address, is_active FROM locations \
         ORDER BY name",
    )
    .fetch_all(&state.db)
    .await
    .map_err(map_db_err)?;
    let locations = rows
        .iter()
        .map(location_from_row)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Json(locations))
}

#[utoipa::path(
    post,
    path = "/api/locations",
    tag = "Locations",
    request_body = LocationInput,
    security(("bearer_auth" = [])),
    responses((status = 201, description = "Create a location", body = Location))
)]
pub async fn create_location(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Json(input): Json<LocationInput>,
) -> Result<(StatusCode, Json<Location>), StatusCode> {
    require_admin(&claims)?;
    if input.name.trim().is_empty() || input.code.trim().is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let code = input.code.trim().to_uppercase();
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO locations (id, name, code, location_type, address, is_active) \
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(id)
    .bind(input.name.trim())
    .bind(&code)
    .bind(input.location_type.as_str())
    .bind(&input.address)
    .bind(input.is_active)
    .execute(&state.db)
    .await
    .map_err(map_db_err)?;

    Ok((
        StatusCode::CREATED,
        Json(Location {
            id,
            name: input.name.trim().to_string(),
            code,
            location_type: input.location_type,
            address: input.address,
            is_active: input.is_active,
        }),
    ))
}

async fn ensure_location_can_deactivate(
    pool: &PgPool,
    location_id: Uuid,
) -> Result<(), StatusCode> {
    let stock: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(quantity), 0)::bigint FROM stock_levels WHERE location_id = $1",
    )
    .bind(location_id)
    .fetch_one(pool)
    .await
    .map_err(map_db_err)?;
    if stock > 0 {
        return Err(StatusCode::CONFLICT);
    }

    let assigned: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM staff WHERE location_id = $1 AND role = 'pos'",
    )
    .bind(location_id)
    .fetch_one(pool)
    .await
    .map_err(map_db_err)?;
    if assigned > 0 {
        return Err(StatusCode::CONFLICT);
    }

    let other_active: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM locations WHERE is_active AND id <> $1")
            .bind(location_id)
            .fetch_one(pool)
            .await
            .map_err(map_db_err)?;
    if other_active == 0 {
        return Err(StatusCode::CONFLICT);
    }
    Ok(())
}

#[utoipa::path(
    put,
    path = "/api/locations/{id}",
    tag = "Locations",
    params(("id" = String, Path, description = "Location UUID")),
    request_body = LocationInput,
    security(("bearer_auth" = [])),
    responses((status = 200, description = "Update a location", body = Location), (status = 404))
)]
pub async fn update_location(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Path(id): Path<Uuid>,
    Json(input): Json<LocationInput>,
) -> Result<Json<Location>, StatusCode> {
    require_admin(&claims)?;
    if input.name.trim().is_empty() || input.code.trim().is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let existing = sqlx::query("SELECT is_active FROM locations WHERE id = $1")
        .bind(id)
        .fetch_optional(&state.db)
        .await
        .map_err(map_db_err)?
        .ok_or(StatusCode::NOT_FOUND)?;
    let was_active: bool = existing.get("is_active");
    if was_active && !input.is_active {
        ensure_location_can_deactivate(&state.db, id).await?;
    }

    let code = input.code.trim().to_uppercase();
    sqlx::query(
        "UPDATE locations SET name = $1, code = $2, location_type = $3, address = $4, is_active = $5 \
         WHERE id = $6",
    )
    .bind(input.name.trim())
    .bind(&code)
    .bind(input.location_type.as_str())
    .bind(&input.address)
    .bind(input.is_active)
    .bind(id)
    .execute(&state.db)
    .await
    .map_err(map_db_err)?;

    Ok(Json(Location {
        id,
        name: input.name.trim().to_string(),
        code,
        location_type: input.location_type,
        address: input.address,
        is_active: input.is_active,
    }))
}

#[utoipa::path(
    delete,
    path = "/api/locations/{id}",
    tag = "Locations",
    params(("id" = String, Path, description = "Location UUID")),
    security(("bearer_auth" = [])),
    responses((status = 204, description = "Deactivate a location"), (status = 409))
)]
pub async fn deactivate_location(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, StatusCode> {
    require_admin(&claims)?;
    let exists = sqlx::query("SELECT is_active FROM locations WHERE id = $1")
        .bind(id)
        .fetch_optional(&state.db)
        .await
        .map_err(map_db_err)?
        .ok_or(StatusCode::NOT_FOUND)?;
    if exists.get::<bool, _>("is_active") {
        ensure_location_can_deactivate(&state.db, id).await?;
        sqlx::query("UPDATE locations SET is_active = FALSE WHERE id = $1")
            .bind(id)
            .execute(&state.db)
            .await
            .map_err(map_db_err)?;
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct StockQuery {
    pub location_id: Option<Uuid>,
    pub search: Option<String>,
}

fn stock_level_from_row(row: &PgRow) -> Result<StockLevel, StatusCode> {
    let product_type: String = row.get("product_type");
    Ok(StockLevel {
        location_id: row.get("location_id"),
        location_name: row.get("location_name"),
        product_id: row.get("product_id"),
        product_name: row.get("product_name"),
        product_type: shared::models::ProductType::from_str(&product_type)
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        quantity: row.get("quantity"),
        total_stock: row.get("total_stock"),
    })
}

async fn fetch_stock_levels(
    pool: &PgPool,
    location_id: Option<Uuid>,
    search: Option<String>,
) -> Result<Vec<StockLevel>, StatusCode> {
    let pattern = search
        .filter(|value| !value.trim().is_empty())
        .map(|value| format!("%{}%", value));
    let rows = sqlx::query(
        "SELECT sl.location_id, l.name AS location_name, sl.product_id, p.name AS product_name, \
                p.product_type, sl.quantity, p.stock AS total_stock \
         FROM stock_levels sl \
         JOIN locations l ON l.id = sl.location_id \
         JOIN products p ON p.id = sl.product_id \
         WHERE ($1::uuid IS NULL OR sl.location_id = $1) \
           AND ($2::text IS NULL OR p.name ILIKE $2) \
         ORDER BY l.name, p.name",
    )
    .bind(location_id)
    .bind(pattern)
    .fetch_all(pool)
    .await
    .map_err(map_db_err)?;
    rows.iter().map(stock_level_from_row).collect()
}

#[utoipa::path(
    get,
    path = "/api/stock",
    tag = "Stock",
    params(
        ("location_id" = Option<String>, Query, description = "Filter by location UUID"),
        ("search" = Option<String>, Query, description = "Product name search")
    ),
    security(("bearer_auth" = [])),
    responses((status = 200, description = "List stock levels", body = [StockLevel]))
)]
pub async fn list_stock(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Query(params): Query<StockQuery>,
) -> Result<Json<Vec<StockLevel>>, StatusCode> {
    require_admin(&claims)?;
    Ok(Json(
        fetch_stock_levels(&state.db, params.location_id, params.search).await?,
    ))
}

#[utoipa::path(
    get,
    path = "/api/stock/me",
    tag = "Stock",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "Stock levels at the caller's location", body = [StockLevel]))
)]
pub async fn my_stock(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
) -> Result<Json<Vec<StockLevel>>, StatusCode> {
    let actor = resolve_actor(&state.db, &claims).await?;
    Ok(Json(
        fetch_stock_levels(&state.db, Some(actor.location_id), None).await?,
    ))
}

#[utoipa::path(
    post,
    path = "/api/stock/adjustments",
    tag = "Stock",
    request_body = StockAdjustmentInput,
    security(("bearer_auth" = [])),
    responses((status = 201, description = "Record a stock adjustment"), (status = 409))
)]
pub async fn create_adjustment(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Json(input): Json<StockAdjustmentInput>,
) -> Result<(StatusCode, Json<serde_json::Value>), StatusCode> {
    require_admin(&claims)?;
    if input.reason.trim().is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let (_, active) = fetch_location(&state.db, input.location_id)
        .await?
        .ok_or(StatusCode::BAD_REQUEST)?;
    if !active {
        return Err(StatusCode::BAD_REQUEST);
    }
    let actor = resolve_actor(&state.db, &claims).await?;
    let items = aggregate_items(&input.items)?;
    let product_ids: Vec<Uuid> = items.iter().map(|(id, _)| *id).collect();

    let mut tx = state.db.begin().await.map_err(map_db_err)?;
    validate_physical_products(&mut tx, &product_ids).await?;
    let rows = lock_levels(&mut tx, input.location_id, &product_ids).await?;
    let available: HashMap<Uuid, i64> = rows
        .iter()
        .map(|row| (row.product_id, row.quantity))
        .collect();

    let increase = input.direction == StockAdjustmentDirection::Increase;
    if !increase {
        for (product_id, quantity) in &items {
            if available.get(product_id).copied().unwrap_or(0) < *quantity {
                return Err(StatusCode::CONFLICT);
            }
        }
    }

    let names: HashMap<Uuid, String> = rows
        .iter()
        .map(|row| (row.product_id, row.product_name.clone()))
        .collect();
    for (product_id, quantity) in &items {
        apply_delta(
            &mut tx,
            input.location_id,
            *product_id,
            if increase { *quantity } else { -*quantity },
        )
        .await?;
    }

    let movement_items: Vec<(Uuid, String, i64)> = items
        .iter()
        .map(|(product_id, quantity)| {
            (
                *product_id,
                names
                    .get(product_id)
                    .cloned()
                    .unwrap_or_else(|| product_id.to_string()),
                *quantity,
            )
        })
        .collect();
    let movement_id = record_movement(
        &mut tx,
        if increase { "adjust_increase" } else { "adjust_decrease" },
        &input.reason,
        &actor,
        if increase { None } else { Some(input.location_id) },
        if increase { Some(input.location_id) } else { None },
        None,
        &movement_items,
    )
    .await?;
    tx.commit().await.map_err(map_db_err)?;

    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({ "movement_id": movement_id })),
    ))
}

#[utoipa::path(
    post,
    path = "/api/stock/transfers",
    tag = "Stock",
    request_body = StockTransferInput,
    security(("bearer_auth" = [])),
    responses((status = 201, description = "Transfer stock between locations"), (status = 409))
)]
pub async fn create_transfer(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Json(input): Json<StockTransferInput>,
) -> Result<(StatusCode, Json<serde_json::Value>), StatusCode> {
    require_admin(&claims)?;
    if input.reason.trim().is_empty() || input.from_location_id == input.to_location_id {
        return Err(StatusCode::BAD_REQUEST);
    }
    let actor = resolve_actor(&state.db, &claims).await?;
    let items = aggregate_items(&input.items)?;
    let product_ids: Vec<Uuid> = items.iter().map(|(id, _)| *id).collect();

    for location in [input.from_location_id, input.to_location_id] {
        let (_, active) = fetch_location(&state.db, location)
            .await?
            .ok_or(StatusCode::BAD_REQUEST)?;
        if !active {
            return Err(StatusCode::BAD_REQUEST);
        }
    }

    let mut tx = state.db.begin().await.map_err(map_db_err)?;
    validate_physical_products(&mut tx, &product_ids).await?;

    // Lock both locations in a globally consistent order to avoid deadlocks.
    let (first, second) = if input.from_location_id < input.to_location_id {
        (input.from_location_id, input.to_location_id)
    } else {
        (input.to_location_id, input.from_location_id)
    };
    let mut rows = lock_levels(&mut tx, first, &product_ids).await?;
    rows.extend(lock_levels(&mut tx, second, &product_ids).await?);

    let mut names: HashMap<Uuid, String> = HashMap::new();
    let mut source: HashMap<Uuid, i64> = HashMap::new();
    for row in &rows {
        names
            .entry(row.product_id)
            .or_insert_with(|| row.product_name.clone());
        if row.location_id == input.from_location_id {
            source.insert(row.product_id, row.quantity);
        }
    }

    for (product_id, quantity) in &items {
        if source.get(product_id).copied().unwrap_or(0) < *quantity {
            return Err(StatusCode::CONFLICT);
        }
    }

    for (product_id, quantity) in &items {
        apply_delta(&mut tx, input.from_location_id, *product_id, -*quantity).await?;
        add_stock(&mut tx, input.to_location_id, *product_id, *quantity).await?;
    }

    let movement_items: Vec<(Uuid, String, i64)> = items
        .iter()
        .map(|(product_id, quantity)| {
            (
                *product_id,
                names
                    .get(product_id)
                    .cloned()
                    .unwrap_or_else(|| product_id.to_string()),
                *quantity,
            )
        })
        .collect();
    let movement_id = record_movement(
        &mut tx,
        "transfer",
        &input.reason,
        &actor,
        Some(input.from_location_id),
        Some(input.to_location_id),
        None,
        &movement_items,
    )
    .await?;
    tx.commit().await.map_err(map_db_err)?;

    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({ "movement_id": movement_id })),
    ))
}

pub async fn apply_sale_stock(
    tx: &mut Transaction<'_, Postgres>,
    location_id: Uuid,
    actor: &ActorContext,
    receipt: &str,
    sale_id: Option<Uuid>,
    items: &[(Uuid, i64)],
) -> Result<(), StatusCode> {
    if items.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut aggregated: HashMap<Uuid, i64> = HashMap::new();
    for (product_id, quantity) in items {
        if *quantity <= 0 {
            return Err(StatusCode::BAD_REQUEST);
        }
        *aggregated.entry(*product_id).or_insert(0) += *quantity;
    }
    let mut product_ids: Vec<Uuid> = aggregated.keys().copied().collect();
    product_ids.sort();
    let physical = physical_product_ids(tx, &product_ids).await?;
    let rows = lock_levels(tx, location_id, &physical).await?;
    let mut names: HashMap<Uuid, String> = HashMap::new();
    let mut available: HashMap<Uuid, i64> = HashMap::new();
    for row in &rows {
        names.insert(row.product_id, row.product_name.clone());
        available.insert(row.product_id, row.quantity);
    }
    for product_id in &physical {
        let required = aggregated.get(product_id).copied().unwrap_or(0);
        if available.get(product_id).copied().unwrap_or(0) < required {
            return Err(StatusCode::CONFLICT);
        }
    }
    for product_id in &physical {
        let quantity = aggregated.get(product_id).copied().unwrap_or(0);
        apply_delta(tx, location_id, *product_id, -quantity).await?;
    }
    let movement_items: Vec<(Uuid, String, i64)> = physical
        .iter()
        .map(|product_id| {
            (
                *product_id,
                names
                    .get(product_id)
                    .cloned()
                    .unwrap_or_else(|| product_id.to_string()),
                aggregated.get(product_id).copied().unwrap_or(0),
            )
        })
        .collect();
    if !movement_items.is_empty() {
        let reference = if receipt.trim().is_empty() {
            sale_id
                .map(|id| id.to_string())
                .unwrap_or_else(|| "sale".to_string())
        } else {
            receipt.trim().to_string()
        };
        record_movement(
            tx,
            "sale",
            &format!("Sale {reference}"),
            actor,
            Some(location_id),
            None,
            sale_id,
            &movement_items,
        )
        .await?;
    }
    Ok(())
}

pub async fn restore_sale_stock(
    tx: &mut Transaction<'_, Postgres>,
    location_id: Uuid,
    actor: &ActorContext,
    sale_id: Uuid,
    items: &[(Uuid, i64)],
    reason: &str,
) -> Result<(), StatusCode> {
    let mut aggregated: HashMap<Uuid, i64> = HashMap::new();
    for (product_id, quantity) in items {
        if *quantity <= 0 {
            return Err(StatusCode::BAD_REQUEST);
        }
        *aggregated.entry(*product_id).or_insert(0) += *quantity;
    }
    let mut product_ids: Vec<Uuid> = aggregated.keys().copied().collect();
    product_ids.sort();
    let existing = sqlx::query(
        "SELECT id FROM products WHERE id = ANY($1) AND product_type = 'physical_good'",
    )
    .bind(&product_ids)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_db_err)?;
    let mut physical: Vec<Uuid> = existing.into_iter().map(|row| row.get("id")).collect();
    physical.sort();
    let rows = lock_levels(tx, location_id, &physical).await?;
    let mut names: HashMap<Uuid, String> = HashMap::new();
    for row in &rows {
        names.insert(row.product_id, row.product_name.clone());
    }
    for product_id in &physical {
        add_stock(
            tx,
            location_id,
            *product_id,
            aggregated.get(product_id).copied().unwrap_or(0),
        )
        .await?;
    }
    let movement_items: Vec<(Uuid, String, i64)> = physical
        .iter()
        .map(|product_id| {
            (
                *product_id,
                names
                    .get(product_id)
                    .cloned()
                    .unwrap_or_else(|| product_id.to_string()),
                aggregated.get(product_id).copied().unwrap_or(0),
            )
        })
        .collect();
    if !movement_items.is_empty() {
        record_movement(
            tx,
            "sale_void",
            reason,
            actor,
            Some(location_id),
            None,
            Some(sale_id),
            &movement_items,
        )
        .await?;
    }
    Ok(())
}

pub async fn reconcile_sale_item_stock(
    tx: &mut Transaction<'_, Postgres>,
    location_id: Uuid,
    actor: &ActorContext,
    sale_id: Uuid,
    old_item: (Uuid, i64),
    new_item: (Uuid, i64),
    reference: &str,
) -> Result<(), StatusCode> {
    if old_item.1 <= 0 || new_item.1 <= 0 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut product_ids = vec![old_item.0, new_item.0];
    product_ids.sort();
    product_ids.dedup();
    let existing = sqlx::query("SELECT id, product_type FROM products WHERE id = ANY($1)")
        .bind(&product_ids)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_db_err)?;
    if !existing.iter().any(|row| row.get::<Uuid, _>("id") == new_item.0) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut physical: Vec<Uuid> = existing
        .into_iter()
        .filter(|row| row.get::<String, _>("product_type") == "physical_good")
        .map(|row| row.get("id"))
        .collect();
    physical.sort();
    let rows = lock_levels(tx, location_id, &physical).await?;
    let mut names: HashMap<Uuid, String> = HashMap::new();
    let mut available: HashMap<Uuid, i64> = HashMap::new();
    for row in &rows {
        names.insert(row.product_id, row.product_name.clone());
        available.insert(row.product_id, row.quantity);
    }
    let old_physical = physical.contains(&old_item.0);
    let new_physical = physical.contains(&new_item.0);
    if new_physical {
        let mut usable = available.get(&new_item.0).copied().unwrap_or(0);
        if old_physical && old_item.0 == new_item.0 {
            usable += old_item.1;
        }
        if usable < new_item.1 {
            return Err(StatusCode::CONFLICT);
        }
    }
    if old_physical {
        add_stock(tx, location_id, old_item.0, old_item.1).await?;
        record_movement(
            tx,
            "sale_void",
            "Sale item updated - previous quantity restored",
            actor,
            Some(location_id),
            None,
            Some(sale_id),
            &[(
                old_item.0,
                names
                    .get(&old_item.0)
                    .cloned()
                    .unwrap_or_else(|| old_item.0.to_string()),
                old_item.1,
            )],
        )
        .await?;
    }
    if new_physical {
        apply_delta(tx, location_id, new_item.0, -new_item.1).await?;
        record_movement(
            tx,
            "sale",
            &format!("Sale item updated {reference}"),
            actor,
            Some(location_id),
            None,
            Some(sale_id),
            &[(
                new_item.0,
                names
                    .get(&new_item.0)
                    .cloned()
                    .unwrap_or_else(|| new_item.0.to_string()),
                new_item.1,
            )],
        )
        .await?;
    }
    Ok(())
}

fn movement_from_row(row: &PgRow) -> Result<StockMovement, StatusCode> {
    let created_at: DateTime<Utc> = row.get("created_at");
    Ok(StockMovement {
        id: row.get("id"),
        movement_type: row.get("movement_type"),
        reason: row.get("reason"),
        performed_by: row.get("performed_by"),
        performed_by_name: row.get("performed_by_name"),
        from_location_id: row.get("from_location_id"),
        from_location_name: row.try_get("from_location_name").ok(),
        to_location_id: row.get("to_location_id"),
        to_location_name: row.try_get("to_location_name").ok(),
        sale_id: row.get("sale_id"),
        created_at,
        items: Vec::new(),
    })
}

#[utoipa::path(
    get,
    path = "/api/stock/movements",
    tag = "Stock",
    params(
        ("location_id" = Option<String>, Query, description = "Location UUID"),
        ("product_id" = Option<String>, Query, description = "Product UUID"),
        ("movement_type" = Option<String>, Query, description = "Movement type"),
        ("start_date" = Option<String>, Query, description = "Start date YYYY-MM-DD"),
        ("end_date" = Option<String>, Query, description = "End date YYYY-MM-DD"),
        ("page" = Option<i64>, Query, description = "Page number"),
        ("limit" = Option<i64>, Query, description = "Page size")
    ),
    security(("bearer_auth" = [])),
    responses((status = 200, description = "List stock movements", body = [StockMovement]))
)]
pub async fn list_movements(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Query(params): Query<StockMovementParams>,
) -> Result<Json<Vec<StockMovement>>, StatusCode> {
    require_admin(&claims)?;
    let limit = params.limit.unwrap_or(20).clamp(1, 200);
    let page = params.page.unwrap_or(1).max(1);
    let offset = (page - 1) * limit;
    let start = params.start_date.filter(|value| !value.is_empty());
    let end = params.end_date.filter(|value| !value.is_empty());
    let movement_type = params.movement_type.filter(|value| !value.is_empty());

    let rows = sqlx::query(
        "SELECT m.id, m.movement_type, m.reason, m.performed_by, m.performed_by_name, \
                m.from_location_id, fl.name AS from_location_name, \
                m.to_location_id, tl.name AS to_location_name, \
                m.sale_id, m.created_at \
         FROM stock_movements m \
         LEFT JOIN locations fl ON fl.id = m.from_location_id \
         LEFT JOIN locations tl ON tl.id = m.to_location_id \
         WHERE ($1::uuid IS NULL OR m.from_location_id = $1 OR m.to_location_id = $1) \
           AND ($2::text IS NULL OR m.movement_type = $2) \
           AND ($3::date IS NULL OR m.created_at >= $3::date) \
           AND ($4::date IS NULL OR m.created_at < ($4::date + INTERVAL '1 day')) \
           AND ($5::uuid IS NULL OR EXISTS ( \
                 SELECT 1 FROM stock_movement_items i \
                  WHERE i.movement_id = m.id AND i.product_id = $5)) \
         ORDER BY m.created_at DESC, m.id DESC \
         LIMIT $6 OFFSET $7",
    )
    .bind(params.location_id)
    .bind(movement_type)
    .bind(start)
    .bind(end)
    .bind(params.product_id)
    .bind(limit)
    .bind(offset)
    .fetch_all(&state.db)
    .await
    .map_err(map_db_err)?;

    let mut movements = rows
        .iter()
        .map(movement_from_row)
        .collect::<Result<Vec<_>, _>>()?;

    if movements.is_empty() {
        return Ok(Json(movements));
    }

    let movement_ids: Vec<Uuid> = movements.iter().map(|movement| movement.id).collect();
    let item_rows = sqlx::query(
        "SELECT movement_id, product_id, product_name, quantity \
         FROM stock_movement_items WHERE movement_id = ANY($1) \
         ORDER BY product_name",
    )
    .bind(movement_ids)
    .fetch_all(&state.db)
    .await
    .map_err(map_db_err)?;

    let mut items_by_movement: HashMap<Uuid, Vec<StockMovementItem>> = HashMap::new();
    for row in item_rows {
        let movement_id: Uuid = row.get("movement_id");
        items_by_movement
            .entry(movement_id)
            .or_default()
            .push(StockMovementItem {
                product_id: row.get("product_id"),
                product_name: row.get("product_name"),
                quantity: row.get("quantity"),
            });
    }
    for movement in &mut movements {
        movement.items = items_by_movement.remove(&movement.id).unwrap_or_default();
    }

    Ok(Json(movements))
}
