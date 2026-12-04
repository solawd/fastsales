//! Double-entry accounting: posting service, tax extraction, and financial statements.
//!
//! The journal is append-only. Every business event that changes money or value posts a
//! balanced entry keyed by `(source_type, source_id, kind)` so retries stay idempotent.

use std::collections::HashMap;
use std::str::FromStr;

use axum::{
    extract::{Extension, Path, Query, State},
    http::StatusCode,
    Json,
};
use chrono::{DateTime, Datelike, NaiveDate, Utc};
use serde::Deserialize;
use sqlx::postgres::{PgRow, Postgres};
use sqlx::{PgPool, Row, Transaction};
use uuid::Uuid;

use shared::models::{
    Account, AccountType, AccountingSettingsInput, AccountingSummary, BalanceSheet, FiscalPeriod,
    FiscalPeriodStatus, JournalEntry, JournalLine, ManualJournalInput, OpeningBalanceInput,
    PaymentMethod, PeriodCloseChecklist, PostPendingResult, ProfitAndLoss, ReconciliationReport,
    ReconciliationRow, StatementLine, TaxCode, TaxComponent, TrialBalance, TrialBalanceRow,
};

use crate::auth::Claims;
use crate::stock::require_admin;
use crate::AppState;

pub type ApiResult<T> = Result<T, (StatusCode, String)>;

fn bad_request(message: impl Into<String>) -> (StatusCode, String) {
    (StatusCode::BAD_REQUEST, message.into())
}

fn conflict(message: impl Into<String>) -> (StatusCode, String) {
    (StatusCode::CONFLICT, message.into())
}

fn not_found(message: impl Into<String>) -> (StatusCode, String) {
    (StatusCode::NOT_FOUND, message.into())
}

pub fn db_err(err: sqlx::Error) -> (StatusCode, String) {
    match &err {
        sqlx::Error::RowNotFound => not_found("Not found"),
        sqlx::Error::Database(db) => {
            let message = db.message().to_string();
            match db.code().as_deref() {
                Some("23505") => conflict("Duplicate accounting record"),
                Some("40001") | Some("40P01") => {
                    conflict("The books changed while posting; retry the operation")
                }
                _ if message.contains("append-only") || message.contains("immutable") => {
                    conflict(message)
                }
                _ if message.contains("unbalanced") => bad_request(message),
                _ => {
                    eprintln!("accounting database error: {message}");
                    (StatusCode::INTERNAL_SERVER_ERROR, message)
                }
            }
        }
        _ => {
            eprintln!("accounting database error: {err}");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Internal server error".to_string(),
            )
        }
    }
}

/// Account codes used by the posting rules, kept in one place so the mapping between
/// business events and the ledger stays auditable.
pub mod accounts {
    pub const RECEIVABLE: &str = "1100";
    pub const INVENTORY: &str = "1200";
    pub const OPENING_EQUITY: &str = "3000";
    pub const REVENUE: &str = "4000";
    pub const DISCOUNTS: &str = "4100";
    pub const COGS: &str = "5000";
    pub const INVENTORY_ADJUSTMENTS: &str = "5200";
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PostingSource {
    Sale,
    SaleReversal,
    StockAdjustment,
    OpeningBalance,
    Manual,
}

impl PostingSource {
    pub fn as_str(&self) -> &'static str {
        match self {
            PostingSource::Sale => "sale",
            PostingSource::SaleReversal => "sale_reversal",
            PostingSource::StockAdjustment => "stock_adjustment",
            PostingSource::OpeningBalance => "opening_balance",
            PostingSource::Manual => "manual",
        }
    }
}

impl FromStr for PostingSource {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "sale" => Ok(PostingSource::Sale),
            "sale_reversal" => Ok(PostingSource::SaleReversal),
            "stock_adjustment" => Ok(PostingSource::StockAdjustment),
            "opening_balance" => Ok(PostingSource::OpeningBalance),
            "manual" => Ok(PostingSource::Manual),
            _ => Err(()),
        }
    }
}

/// One side of a journal line, expressed with an account code so callers stay readable.
#[derive(Clone, Debug)]
pub struct PostingLine {
    pub account_code: String,
    pub debit_cents: i64,
    pub credit_cents: i64,
    pub memo: Option<String>,
    pub location_id: Option<Uuid>,
    pub customer_id: Option<Uuid>,
    pub product_id: Option<Uuid>,
    pub staff_id: Option<Uuid>,
}

impl PostingLine {
    pub fn debit(account_code: &str, amount_cents: i64) -> Self {
        Self {
            account_code: account_code.to_string(),
            debit_cents: amount_cents,
            credit_cents: 0,
            memo: None,
            location_id: None,
            customer_id: None,
            product_id: None,
            staff_id: None,
        }
    }

    pub fn credit(account_code: &str, amount_cents: i64) -> Self {
        Self {
            account_code: account_code.to_string(),
            debit_cents: 0,
            credit_cents: amount_cents,
            memo: None,
            location_id: None,
            customer_id: None,
            product_id: None,
            staff_id: None,
        }
    }

    pub fn with_memo(mut self, memo: impl Into<String>) -> Self {
        self.memo = Some(memo.into());
        self
    }

    pub fn at_location(mut self, location_id: Option<Uuid>) -> Self {
        self.location_id = location_id;
        self
    }

    pub fn for_customer(mut self, customer_id: Option<Uuid>) -> Self {
        self.customer_id = customer_id;
        self
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PostedEntry {
    pub id: Uuid,
    pub entry_no: i64,
}

pub fn reverse_lines(lines: &[PostingLine]) -> Vec<PostingLine> {
    lines
        .iter()
        .map(|line| PostingLine {
            account_code: line.account_code.clone(),
            debit_cents: line.credit_cents,
            credit_cents: line.debit_cents,
            memo: line.memo.clone(),
            location_id: line.location_id,
            customer_id: line.customer_id,
            product_id: line.product_id,
            staff_id: line.staff_id,
        })
        .collect()
}

pub fn totals(lines: &[PostingLine]) -> (i64, i64) {
    lines.iter().fold((0i64, 0i64), |(debit, credit), line| {
        (debit + line.debit_cents, credit + line.credit_cents)
    })
}

fn assert_balanced(lines: &[PostingLine]) -> ApiResult<()> {
    if let Some(line) = lines
        .iter()
        .find(|line| line.debit_cents < 0 || line.credit_cents < 0)
    {
        return Err(bad_request(format!(
            "Journal lines must be non-negative (account {})",
            line.account_code
        )));
    }
    if let Some(line) = lines
        .iter()
        .find(|line| line.debit_cents == 0 && line.credit_cents == 0)
    {
        return Err(bad_request(format!(
            "Account {} has no amount; remove the empty line",
            line.account_code
        )));
    }
    let (debit, credit) = totals(lines);
    if debit != credit {
        return Err(bad_request(format!(
            "Journal entry does not balance: debit {debit} credit {credit}"
        )));
    }
    Ok(())
}

/// Posts a balanced entry. An existing entry for the same source is returned unchanged,
/// so retries and catch-up runs never double-post.
#[allow(clippy::too_many_arguments)]
pub async fn post_entry(
    tx: &mut Transaction<'_, Postgres>,
    entry_date: NaiveDate,
    source: PostingSource,
    source_id: Uuid,
    kind: &str,
    reversal_of_id: Option<Uuid>,
    memo: &str,
    posted_by: Option<Uuid>,
    lines: &[PostingLine],
) -> ApiResult<Option<PostedEntry>> {
    assert_balanced(lines)?;
    if totals(lines).0 == 0 {
        return Ok(None);
    }

    if let Some(existing) = sqlx::query(
        "SELECT id, entry_no FROM journal_entries \
          WHERE source_type = $1 AND source_id = $2 AND kind = $3",
    )
    .bind(source.as_str())
    .bind(source_id)
    .bind(kind)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_err)?
    {
        return Ok(Some(PostedEntry {
            id: existing.get("id"),
            entry_no: existing.get("entry_no"),
        }));
    }

    let (period_id, status, period_name) = period_for_date(tx, entry_date).await?;
    if status == FiscalPeriodStatus::Closed {
        return Err(conflict(format!(
            "Fiscal period {} is closed",
            period_name.unwrap_or_default()
        )));
    }

    let entry_id = Uuid::new_v4();
    let entry_no: i64 = sqlx::query_scalar(
        "INSERT INTO journal_entries \
         (id, entry_date, period_id, source_type, source_id, kind, reversal_of_id, memo, posted_by) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) RETURNING entry_no",
    )
    .bind(entry_id)
    .bind(entry_date)
    .bind(period_id)
    .bind(source.as_str())
    .bind(source_id)
    .bind(kind)
    .bind(reversal_of_id)
    .bind(memo)
    .bind(posted_by)
    .fetch_one(&mut **tx)
    .await
    .map_err(db_err)?;

    for line in lines {
        let account_id = resolve_account(tx, &line.account_code).await?;
        sqlx::query(
            "INSERT INTO journal_lines \
             (id, entry_id, account_id, debit_cents, credit_cents, memo, location_id, customer_id, product_id, staff_id) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        )
        .bind(Uuid::new_v4())
        .bind(entry_id)
        .bind(account_id)
        .bind(line.debit_cents)
        .bind(line.credit_cents)
        .bind(&line.memo)
        .bind(line.location_id)
        .bind(line.customer_id)
        .bind(line.product_id)
        .bind(line.staff_id)
        .execute(&mut **tx)
        .await
        .map_err(db_err)?;
    }

    Ok(Some(PostedEntry { id: entry_id, entry_no }))
}

/// Resolves the period covering a date and takes a shared lock so a concurrent close
/// cannot slip in between the check and the journal insert.
async fn period_for_date(
    tx: &mut Transaction<'_, Postgres>,
    entry_date: NaiveDate,
) -> ApiResult<(Uuid, FiscalPeriodStatus, Option<String>)> {
    let row = sqlx::query(
        "SELECT id, name, status FROM fiscal_periods \
          WHERE start_date <= $1 AND end_date >= $1 \
          ORDER BY start_date DESC LIMIT 1 FOR SHARE",
    )
    .bind(entry_date)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_err)?;
    let row = row.ok_or_else(|| {
        bad_request(format!(
            "No fiscal period covers {entry_date}; create the period before posting"
        ))
    })?;
    let status = FiscalPeriodStatus::from_str(&row.get::<String, _>("status"))
        .map_err(|_| bad_request("Unknown fiscal period status"))?;
    Ok((row.get("id"), status, Some(row.get::<String, _>("name"))))
}

async fn resolve_account(tx: &mut Transaction<'_, Postgres>, code: &str) -> ApiResult<Uuid> {
    let row = sqlx::query("SELECT id, is_postable, is_active FROM accounts WHERE code = $1")
        .bind(code)
        .fetch_optional(&mut **tx)
        .await
        .map_err(db_err)?;
    let row = row.ok_or_else(|| bad_request(format!("Unknown account code {code}")))?;
    if !row.get::<bool, _>("is_postable") || !row.get::<bool, _>("is_active") {
        return Err(bad_request(format!("Account {code} cannot be posted to")));
    }
    Ok(row.get("id"))
}

// ---------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct LedgerSettings {
    pub posting_enabled: bool,
    pub go_live_date: Option<NaiveDate>,
    pub fiscal_year_start_month: i32,
    pub tax_enabled: bool,
    pub timezone: String,
}

const SETTINGS_SQL: &str = "SELECT s.posting_enabled, s.go_live_date, s.fiscal_year_start_month, \
        COALESCE(b.tax_enabled, FALSE) AS tax_enabled, \
        COALESCE(NULLIF(b.timezone, ''), 'Africa/Accra') AS timezone \
   FROM accounting_settings s LEFT JOIN business_settings b ON TRUE WHERE s.id";

fn settings_from_row(row: &PgRow) -> LedgerSettings {
    LedgerSettings {
        posting_enabled: row.get("posting_enabled"),
        go_live_date: row.get("go_live_date"),
        fiscal_year_start_month: row.get("fiscal_year_start_month"),
        tax_enabled: row.get("tax_enabled"),
        timezone: row.get("timezone"),
    }
}

fn default_settings() -> LedgerSettings {
    LedgerSettings {
        posting_enabled: false,
        go_live_date: None,
        fiscal_year_start_month: 1,
        tax_enabled: false,
        timezone: "Africa/Accra".to_string(),
    }
}

pub async fn load_settings(pool: &PgPool) -> ApiResult<LedgerSettings> {
    let row = sqlx::query(SETTINGS_SQL)
        .fetch_optional(pool)
        .await
        .map_err(db_err)?;
    Ok(row
        .as_ref()
        .map(settings_from_row)
        .unwrap_or_else(default_settings))
}

async fn load_settings_tx(tx: &mut Transaction<'_, Postgres>) -> ApiResult<LedgerSettings> {
    let row = sqlx::query(SETTINGS_SQL)
        .fetch_optional(&mut **tx)
        .await
        .map_err(db_err)?;
    Ok(row
        .as_ref()
        .map(settings_from_row)
        .unwrap_or_else(default_settings))
}

/// Business-local calendar date for a UTC instant, so a sale posts on the day the shop
/// recorded it rather than the UTC day. PostgreSQL owns the timezone database.
pub async fn business_date(
    tx: &mut Transaction<'_, Postgres>,
    instant: DateTime<Utc>,
    timezone: &str,
) -> ApiResult<NaiveDate> {
    let date: NaiveDate = sqlx::query_scalar("SELECT ($1::timestamptz AT TIME ZONE $2)::date")
        .bind(instant)
        .bind(timezone)
        .fetch_one(&mut **tx)
        .await
        .map_err(db_err)?;
    Ok(date)
}

// ---------------------------------------------------------------------------
// Tax
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct TaxComponentRate {
    pub name: String,
    pub rate_bps: i64,
    pub basis: String,
    pub account_code: String,
}

#[derive(Clone, Debug)]
pub struct TaxBreakdown {
    pub net_cents: i64,
    pub tax_cents: i64,
    pub parts: Vec<(TaxComponentRate, i64)>,
}

pub async fn tax_components_for(
    tx: &mut Transaction<'_, Postgres>,
    tax_code_id: Option<Uuid>,
    on_date: NaiveDate,
) -> ApiResult<Vec<TaxComponentRate>> {
    let Some(tax_code_id) = tax_code_id else {
        return Ok(Vec::new());
    };
    let rows = sqlx::query(
        "SELECT c.name, c.rate_bps::BIGINT AS rate_bps, c.basis, a.code AS account_code \
           FROM tax_components c JOIN accounts a ON a.id = c.account_id \
          WHERE c.tax_code_id = $1 AND c.effective_from <= $2 \
            AND (c.effective_to IS NULL OR c.effective_to >= $2) \
          ORDER BY c.sort_order, c.name",
    )
    .bind(tax_code_id)
    .bind(on_date)
    .fetch_all(&mut **tx)
    .await
    .map_err(db_err)?;
    Ok(rows
        .into_iter()
        .map(|row| TaxComponentRate {
            name: row.get("name"),
            rate_bps: row.get("rate_bps"),
            basis: row.get("basis"),
            account_code: row.get("account_code"),
        })
        .collect())
}

/// Splits a tax-inclusive amount into its net value and each levy. Largest-remainder
/// rounding keeps the parts adding back to the gross exactly.
pub fn extract_tax(gross_cents: i64, components: &[TaxComponentRate]) -> TaxBreakdown {
    let passthrough = || TaxBreakdown {
        net_cents: gross_cents,
        tax_cents: 0,
        parts: Vec::new(),
    };
    if components.is_empty() || gross_cents <= 0 {
        return passthrough();
    }

    // Levies apply to the net value; VAT applies to the net plus the levies before it.
    let mut factor = 1.0f64;
    for component in components {
        let rate = component.rate_bps as f64 / 10_000.0;
        if component.basis == "net_plus_prior" {
            factor *= 1.0 + rate;
        } else {
            factor += rate;
        }
    }
    if factor <= 1.0 {
        return passthrough();
    }

    let net_exact = gross_cents as f64 / factor;
    let net_cents = (net_exact - 1e-9).round() as i64;

    let mut basis = net_exact;
    let exact: Vec<f64> = components
        .iter()
        .map(|component| {
            let rate = component.rate_bps as f64 / 10_000.0;
            let amount = if component.basis == "net_plus_prior" {
                basis * rate
            } else {
                net_exact * rate
            };
            basis += amount;
            amount
        })
        .collect();

    let mut amounts: Vec<i64> = exact.iter().map(|value| value.floor() as i64).collect();
    let mut remainder = gross_cents - net_cents - amounts.iter().sum::<i64>();

    let mut order: Vec<usize> = (0..exact.len()).collect();
    order.sort_by(|a, b| {
        let fa = exact[*a] - exact[*a].floor();
        let fb = exact[*b] - exact[*b].floor();
        fb.partial_cmp(&fa).unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut cursor = 0usize;
    while remainder > 0 {
        amounts[order[cursor % order.len()]] += 1;
        remainder -= 1;
        cursor += 1;
    }
    while remainder < 0 {
        let target = order[cursor % order.len()];
        if amounts[target] > 0 {
            amounts[target] -= 1;
            remainder += 1;
        }
        cursor += 1;
        if cursor > 10_000 {
            break;
        }
    }

    TaxBreakdown {
        net_cents,
        tax_cents: amounts.iter().sum(),
        parts: components.iter().cloned().zip(amounts).collect(),
    }
}

// ---------------------------------------------------------------------------
// Posting rules
// ---------------------------------------------------------------------------

pub async fn payment_method_account(
    tx: &mut Transaction<'_, Postgres>,
    method_code: &str,
) -> ApiResult<String> {
    let row = sqlx::query(
        "SELECT a.code FROM payment_methods m JOIN accounts a ON a.id = m.account_id \
          WHERE m.code = $1 AND m.is_active",
    )
    .bind(method_code)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_err)?;
    row.map(|row| row.get("code"))
        .ok_or_else(|| bad_request(format!("Unknown or inactive payment method {method_code}")))
}

/// Everything needed to journal a sale, taken from the persisted document so the entry
/// can never drift from the sale.
#[derive(Clone, Debug)]
pub struct SalePosting {
    pub gross_cents: i64,
    pub discount_cents: i64,
    pub net_cents: i64,
    pub tax_lines: Vec<(String, i64)>,
    pub cost_cents: i64,
    pub settlements: Vec<(String, i64)>,
}

/// Sale journal:
/// Dr each settlement + Dr receivable for any shortfall + Dr discounts
/// = Cr revenue (net of tax, gross of discount) + Cr tax components + Cr inventory relief.
pub async fn sale_lines(
    tx: &mut Transaction<'_, Postgres>,
    posting: &SalePosting,
    location_id: Option<Uuid>,
    customer_id: Option<Uuid>,
) -> ApiResult<Vec<PostingLine>> {
    let mut lines = Vec::new();
    let mut settled = 0i64;
    for (method_code, amount) in &posting.settlements {
        if *amount == 0 {
            continue;
        }
        let account = payment_method_account(tx, method_code).await?;
        lines.push(
            PostingLine::debit(&account, *amount)
                .with_memo(format!("Payment received ({method_code})"))
                .at_location(location_id)
                .for_customer(customer_id),
        );
        settled += *amount;
    }
    if settled < posting.gross_cents {
        lines.push(
            PostingLine::debit(accounts::RECEIVABLE, posting.gross_cents - settled)
                .with_memo("Balance on account")
                .at_location(location_id)
                .for_customer(customer_id),
        );
    }
    if posting.discount_cents > 0 {
        lines.push(
            PostingLine::debit(accounts::DISCOUNTS, posting.discount_cents)
                .with_memo("Sales discount")
                .at_location(location_id),
        );
    }
    let revenue_credit = posting.net_cents + posting.discount_cents;
    if revenue_credit > 0 {
        lines.push(
            PostingLine::credit(accounts::REVENUE, revenue_credit)
                .with_memo("Sales revenue")
                .at_location(location_id),
        );
    }
    for (account_code, amount) in &posting.tax_lines {
        if *amount != 0 {
            lines.push(
                PostingLine::credit(account_code, *amount)
                    .with_memo("Output tax")
                    .at_location(location_id),
            );
        }
    }
    if posting.cost_cents > 0 {
        lines.push(
            PostingLine::debit(accounts::COGS, posting.cost_cents)
                .with_memo("Cost of goods sold")
                .at_location(location_id),
        );
        lines.push(
            PostingLine::credit(accounts::INVENTORY, posting.cost_cents)
                .with_memo("Inventory relieved")
                .at_location(location_id),
        );
    }
    assert_balanced(&lines)?;
    Ok(lines)
}

/// Stock adjustments move inventory value against the adjustment expense account.
pub fn adjustment_lines(
    value_delta_cents: i64,
    location_id: Option<Uuid>,
    reason: &str,
) -> Vec<PostingLine> {
    match value_delta_cents.cmp(&0) {
        std::cmp::Ordering::Equal => Vec::new(),
        std::cmp::Ordering::Greater => vec![
            PostingLine::debit(accounts::INVENTORY, value_delta_cents)
                .with_memo(reason)
                .at_location(location_id),
            PostingLine::credit(accounts::INVENTORY_ADJUSTMENTS, value_delta_cents)
                .with_memo(reason)
                .at_location(location_id),
        ],
        std::cmp::Ordering::Less => vec![
            PostingLine::debit(accounts::INVENTORY_ADJUSTMENTS, -value_delta_cents)
                .with_memo(reason)
                .at_location(location_id),
            PostingLine::credit(accounts::INVENTORY, -value_delta_cents)
                .with_memo(reason)
                .at_location(location_id),
        ],
    }
}

// ---------------------------------------------------------------------------
// Invoice numbering
// ---------------------------------------------------------------------------

/// Allocates the next document number for a location and fiscal year. The row lock
/// serialises concurrent sales at the same location.
pub async fn next_document_number(
    tx: &mut Transaction<'_, Postgres>,
    location_id: Uuid,
    fiscal_year: i32,
    document_type: &str,
) -> ApiResult<String> {
    let next: i64 = sqlx::query_scalar(
        "INSERT INTO invoice_sequences (location_id, fiscal_year, document_type, next_number) \
         VALUES ($1, $2, $3, 2) \
         ON CONFLICT (location_id, fiscal_year, document_type) \
         DO UPDATE SET next_number = invoice_sequences.next_number + 1 \
         RETURNING next_number - 1",
    )
    .bind(location_id)
    .bind(fiscal_year)
    .bind(document_type)
    .fetch_one(&mut **tx)
    .await
    .map_err(db_err)?;
    let prefix = if document_type == "credit_note" {
        "CN"
    } else {
        "INV"
    };
    Ok(format!("{prefix}-{fiscal_year}-{next:06}"))
}

/// One opening entry per fiscal year. Deriving the id from the year means a repeated
/// submission collides on the journal's unique key instead of posting a second set of
/// opening balances that the append-only journal could never remove.
fn opening_balance_source_id(entry_date: NaiveDate) -> Uuid {
    Uuid::from_u128(0x0000_0000_0000_4000_8000_0000_0000_0000u128 | entry_date.year() as u128)
}

// ---------------------------------------------------------------------------
// Reads
// ---------------------------------------------------------------------------

fn account_from_row(row: &PgRow) -> Account {
    Account {
        id: row.get("id"),
        code: row.get("code"),
        name: row.get("name"),
        account_type: AccountType::from_str(&row.get::<String, _>("account_type"))
            .unwrap_or(AccountType::Asset),
        normal_side: row.get("normal_side"),
        parent_id: row.get("parent_id"),
        is_postable: row.get("is_postable"),
        currency: row.get("currency"),
        is_active: row.get("is_active"),
    }
}

pub async fn list_accounts(pool: &PgPool) -> ApiResult<Vec<Account>> {
    let rows = sqlx::query(
        "SELECT id, code, name, account_type, normal_side, parent_id, is_postable, currency, is_active \
           FROM accounts ORDER BY code",
    )
    .fetch_all(pool)
    .await
    .map_err(db_err)?;
    Ok(rows.iter().map(account_from_row).collect())
}

pub async fn list_payment_methods(pool: &PgPool) -> ApiResult<Vec<PaymentMethod>> {
    let rows = sqlx::query(
        "SELECT m.code, m.name, m.account_id, a.code AS account_code, m.is_cash, m.is_active \
           FROM payment_methods m JOIN accounts a ON a.id = m.account_id \
          ORDER BY m.sort_order, m.code",
    )
    .fetch_all(pool)
    .await
    .map_err(db_err)?;
    Ok(rows
        .into_iter()
        .map(|row| PaymentMethod {
            code: row.get("code"),
            name: row.get("name"),
            account_id: row.get("account_id"),
            account_code: row.get("account_code"),
            is_cash: row.get("is_cash"),
            is_active: row.get("is_active"),
        })
        .collect())
}

pub async fn list_tax_codes(pool: &PgPool) -> ApiResult<Vec<TaxCode>> {
    let codes = sqlx::query("SELECT id, code, name, is_active FROM tax_codes ORDER BY code")
        .fetch_all(pool)
        .await
        .map_err(db_err)?;
    let components = sqlx::query(
        "SELECT c.id, c.tax_code_id, c.name, c.rate_bps::BIGINT AS rate_bps, c.basis, c.account_id, \
                a.code AS account_code, c.effective_from, c.effective_to \
           FROM tax_components c JOIN accounts a ON a.id = c.account_id \
          ORDER BY c.tax_code_id, c.sort_order",
    )
    .fetch_all(pool)
    .await
    .map_err(db_err)?;
    let mut grouped: HashMap<Uuid, Vec<TaxComponent>> = HashMap::new();
    for row in components {
        grouped
            .entry(row.get("tax_code_id"))
            .or_default()
            .push(TaxComponent {
                id: row.get("id"),
                code: row.get("name"),
                name: row.get("name"),
                rate_bps: row.get("rate_bps"),
                basis: row.get("basis"),
                account_id: row.get("account_id"),
                account_code: row.get("account_code"),
                effective_from: row.get("effective_from"),
                effective_to: row.get("effective_to"),
            });
    }
    Ok(codes
        .into_iter()
        .map(|row| {
            let id: Uuid = row.get("id");
            TaxCode {
                id,
                code: row.get("code"),
                name: row.get("name"),
                is_active: row.get("is_active"),
                components: grouped.remove(&id).unwrap_or_default(),
            }
        })
        .collect())
}

const PERIOD_SQL: &str = "SELECT p.id, p.name, p.start_date, p.end_date, p.status, p.closed_at, \
        p.closed_by, (SELECT COUNT(*) FROM journal_entries e WHERE e.period_id = p.id) AS entry_count \
   FROM fiscal_periods p";

fn period_from_row(row: &PgRow) -> FiscalPeriod {
    FiscalPeriod {
        id: row.get("id"),
        name: row.get("name"),
        start_date: row.get("start_date"),
        end_date: row.get("end_date"),
        status: FiscalPeriodStatus::from_str(&row.get::<String, _>("status"))
            .unwrap_or(FiscalPeriodStatus::Open),
        closed_at: row.get("closed_at"),
        closed_by: row.get("closed_by"),
        entry_count: row.try_get("entry_count").unwrap_or(0),
    }
}

pub async fn list_periods(pool: &PgPool) -> ApiResult<Vec<FiscalPeriod>> {
    let sql = format!("{PERIOD_SQL} ORDER BY p.start_date DESC");
    let rows = sqlx::query(&sql).fetch_all(pool).await.map_err(db_err)?;
    Ok(rows.iter().map(period_from_row).collect())
}

pub async fn trial_balance(
    pool: &PgPool,
    start: NaiveDate,
    end: NaiveDate,
) -> ApiResult<TrialBalance> {
    let rows = sqlx::query(
        "SELECT a.id AS account_id, a.code, a.name, a.account_type, \
                COALESCE(SUM(l.debit_cents), 0)::BIGINT AS debit_cents, \
                COALESCE(SUM(l.credit_cents), 0)::BIGINT AS credit_cents \
           FROM accounts a \
           JOIN journal_lines l ON l.account_id = a.id \
           JOIN journal_entries e ON e.id = l.entry_id \
          WHERE e.entry_date BETWEEN $1 AND $2 \
          GROUP BY a.id, a.code, a.name, a.account_type ORDER BY a.code",
    )
    .bind(start)
    .bind(end)
    .fetch_all(pool)
    .await
    .map_err(db_err)?;

    let mut out = Vec::with_capacity(rows.len());
    for row in &rows {
        let account_type = AccountType::from_str(&row.get::<String, _>("account_type"))
            .unwrap_or(AccountType::Asset);
        let debit: i64 = row.get("debit_cents");
        let credit: i64 = row.get("credit_cents");
        if debit == 0 && credit == 0 {
            continue;
        }
        let balance = match account_type {
            AccountType::Asset | AccountType::Expense => debit - credit,
            _ => credit - debit,
        };
        out.push(TrialBalanceRow {
            account_id: row.get("account_id"),
            code: row.get("code"),
            name: row.get("name"),
            account_type,
            debit_cents: debit,
            credit_cents: credit,
            balance_cents: balance,
        });
    }
    let total_debit_cents = out.iter().map(|row| row.debit_cents).sum();
    let total_credit_cents = out.iter().map(|row| row.credit_cents).sum();
    Ok(TrialBalance {
        start_date: start,
        end_date: end,
        rows: out,
        total_debit_cents,
        total_credit_cents,
    })
}

pub async fn profit_and_loss(
    pool: &PgPool,
    start: NaiveDate,
    end: NaiveDate,
) -> ApiResult<ProfitAndLoss> {
    let rows = sqlx::query(
        "SELECT a.id AS account_id, a.code, a.name, a.account_type, \
                CASE WHEN a.account_type = 'revenue' \
                     THEN SUM(l.credit_cents) - SUM(l.debit_cents) \
                     ELSE SUM(l.debit_cents) - SUM(l.credit_cents) END::BIGINT AS amount_cents \
           FROM accounts a \
           JOIN journal_lines l ON l.account_id = a.id \
           JOIN journal_entries e ON e.id = l.entry_id \
          WHERE e.entry_date BETWEEN $1 AND $2 AND a.account_type IN ('revenue', 'expense') \
          GROUP BY a.id, a.code, a.name, a.account_type ORDER BY a.code",
    )
    .bind(start)
    .bind(end)
    .fetch_all(pool)
    .await
    .map_err(db_err)?;

    let mut revenue = Vec::new();
    let mut cost_of_sales = Vec::new();
    let mut expenses = Vec::new();
    for row in &rows {
        let line = StatementLine {
            account_id: row.get("account_id"),
            code: row.get("code"),
            name: row.get("name"),
            amount_cents: row.get("amount_cents"),
        };
        match row.get::<String, _>("account_type").as_str() {
            "revenue" => revenue.push(line),
            _ if line.code == accounts::COGS => cost_of_sales.push(line),
            _ => expenses.push(line),
        }
    }

    let total_revenue_cents: i64 = revenue.iter().map(|line| line.amount_cents).sum();
    let total_cost_of_sales_cents: i64 = cost_of_sales.iter().map(|line| line.amount_cents).sum();
    let total_expenses_cents: i64 = expenses.iter().map(|line| line.amount_cents).sum();
    let gross_profit_cents = total_revenue_cents - total_cost_of_sales_cents;

    Ok(ProfitAndLoss {
        start_date: start,
        end_date: end,
        revenue,
        total_revenue_cents,
        cost_of_sales,
        total_cost_of_sales_cents,
        gross_profit_cents,
        expenses,
        total_expenses_cents,
        net_profit_cents: gross_profit_cents - total_expenses_cents,
    })
}

pub async fn balance_sheet(pool: &PgPool, as_of: NaiveDate) -> ApiResult<BalanceSheet> {
    let rows = sqlx::query(
        "SELECT a.id AS account_id, a.code, a.name, a.account_type, \
                (SUM(l.debit_cents) - SUM(l.credit_cents))::BIGINT AS debit_balance \
           FROM accounts a \
           JOIN journal_lines l ON l.account_id = a.id \
           JOIN journal_entries e ON e.id = l.entry_id \
          WHERE e.entry_date <= $1 AND a.account_type IN ('asset', 'liability', 'equity') \
          GROUP BY a.id, a.code, a.name, a.account_type ORDER BY a.code",
    )
    .bind(as_of)
    .fetch_all(pool)
    .await
    .map_err(db_err)?;

    let mut assets = Vec::new();
    let mut liabilities = Vec::new();
    let mut equity = Vec::new();
    for row in &rows {
        let debit_balance: i64 = row.get("debit_balance");
        let account_type = AccountType::from_str(&row.get::<String, _>("account_type"))
            .unwrap_or(AccountType::Asset);
        let line = StatementLine {
            account_id: row.get("account_id"),
            code: row.get("code"),
            name: row.get("name"),
            // Statements show each balance in the account's natural direction.
            amount_cents: match account_type {
                AccountType::Asset => debit_balance,
                _ => -debit_balance,
            },
        };
        match account_type {
            AccountType::Asset => assets.push(line),
            AccountType::Liability => liabilities.push(line),
            AccountType::Equity => equity.push(line),
            _ => {}
        }
    }

    let epoch = NaiveDate::from_ymd_opt(1970, 1, 1).unwrap_or(as_of);
    let pnl = profit_and_loss(pool, epoch, as_of).await?;

    let total_assets_cents: i64 = assets.iter().map(|line| line.amount_cents).sum();
    let total_liabilities_cents: i64 = liabilities.iter().map(|line| line.amount_cents).sum();
    let equity_accounts: i64 = equity.iter().map(|line| line.amount_cents).sum();
    // Earnings not yet closed to retained earnings are what keeps the identity true.
    let current_year_earnings_cents = pnl.net_profit_cents;
    let total_equity_cents = equity_accounts + current_year_earnings_cents;
    let total_liabilities_and_equity_cents = total_liabilities_cents + total_equity_cents;

    Ok(BalanceSheet {
        as_of,
        assets,
        total_assets_cents,
        liabilities,
        total_liabilities_cents,
        equity,
        total_equity_cents,
        current_year_earnings_cents,
        total_liabilities_and_equity_cents,
        balanced: total_assets_cents == total_liabilities_and_equity_cents,
    })
}

async fn today(pool: &PgPool) -> ApiResult<NaiveDate> {
    sqlx::query_scalar("SELECT CURRENT_DATE")
        .fetch_one(pool)
        .await
        .map_err(db_err)
}

async fn current_period(
    pool: &PgPool,
    on_date: NaiveDate,
) -> ApiResult<(Uuid, String, NaiveDate, NaiveDate)> {
    let row = sqlx::query(
        "SELECT id, name, start_date, end_date FROM fiscal_periods \
          WHERE start_date <= $1 AND end_date >= $1 ORDER BY start_date DESC LIMIT 1",
    )
    .bind(on_date)
    .fetch_optional(pool)
    .await
    .map_err(db_err)?;
    match row {
        Some(row) => Ok((
            row.get("id"),
            row.get("name"),
            row.get("start_date"),
            row.get("end_date"),
        )),
        None => Err(not_found("No fiscal period covers the current date")),
    }
}

pub async fn summary(pool: &PgPool) -> ApiResult<AccountingSummary> {
    let settings = load_settings(pool).await?;
    let day = today(pool).await?;
    let (period_id, period_name, _, _) = current_period(pool, day).await?;

    let unposted_sales: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM sales WHERE journal_entry_id IS NULL AND status = 'posted' \
            AND date_and_time::date >= COALESCE((SELECT go_live_date FROM accounting_settings WHERE id), '0001-01-01')",
    )
    .fetch_one(pool)
    .await
    .map_err(db_err)?;

    let current_period_entries: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM journal_entries e JOIN fiscal_periods p ON p.id = e.period_id \
          WHERE p.start_date <= $1 AND p.end_date >= $1",
    )
    .bind(day)
    .fetch_one(pool)
    .await
    .map_err(db_err)?;

    let ar_outstanding_cents: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(l.debit_cents - l.credit_cents), 0)::BIGINT FROM journal_lines l \
           JOIN accounts a ON a.id = l.account_id WHERE a.code = $1",
    )
    .bind(accounts::RECEIVABLE)
    .fetch_one(pool)
    .await
    .map_err(db_err)?;

    let cash_and_bank_cents: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(l.debit_cents - l.credit_cents), 0)::BIGINT FROM journal_lines l \
           JOIN accounts a ON a.id = l.account_id \
          WHERE a.account_type = 'asset' AND a.code < '1100'",
    )
    .fetch_one(pool)
    .await
    .map_err(db_err)?;

    let inventory_value_cents: i64 =
        sqlx::query_scalar("SELECT COALESCE(SUM(value_cents), 0)::BIGINT FROM stock_levels")
            .fetch_one(pool)
            .await
            .map_err(db_err)?;

    let revenue_this_period_cents: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(l.credit_cents - l.debit_cents), 0)::BIGINT FROM journal_lines l \
           JOIN accounts a ON a.id = l.account_id JOIN journal_entries e ON e.id = l.entry_id \
          WHERE a.account_type = 'revenue' AND e.period_id = $1",
    )
    .bind(period_id)
    .fetch_one(pool)
    .await
    .map_err(db_err)?;

    let expenses_this_period_cents: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(l.debit_cents - l.credit_cents), 0)::BIGINT FROM journal_lines l \
           JOIN accounts a ON a.id = l.account_id JOIN journal_entries e ON e.id = l.entry_id \
          WHERE a.account_type = 'expense' AND e.period_id = $1",
    )
    .bind(period_id)
    .fetch_one(pool)
    .await
    .map_err(db_err)?;

    Ok(AccountingSummary {
        posting_enabled: settings.posting_enabled,
        go_live_date: settings.go_live_date,
        tax_enabled: settings.tax_enabled,
        unposted_sales,
        open_period: Some(period_name),
        current_period_entries,
        ar_outstanding_cents,
        cash_and_bank_cents,
        inventory_value_cents,
        revenue_this_period_cents,
        expenses_this_period_cents,
    })
}

const ENTRY_SQL: &str = "SELECT e.id, e.entry_no, e.entry_date, e.period_id, p.name AS period_name, \
        e.source_type, e.source_id, e.kind, e.reversal_of_id, e.memo, e.posted_by, \
        s.name AS posted_by_name, e.posted_at AS created_at \
   FROM journal_entries e JOIN fiscal_periods p ON p.id = e.period_id \
   LEFT JOIN (SELECT id, TRIM(COALESCE(first_name, '') || ' ' || COALESCE(last_name, '')) AS name \
                FROM staff) s ON s.id = e.posted_by";

async fn journal_lines_for(
    pool: &PgPool,
    entry_id: Uuid,
    account_code: Option<&str>,
) -> ApiResult<Vec<JournalLine>> {
    let rows = sqlx::query(
        "SELECT l.id, l.account_id, a.code AS account_code, a.name AS account_name, \
                l.debit_cents, l.credit_cents, l.memo, l.location_id, l.customer_id, \
                l.product_id, l.staff_id \
           FROM journal_lines l JOIN accounts a ON a.id = l.account_id \
          WHERE l.entry_id = $1 AND ($2::text IS NULL OR a.code = $2) ORDER BY a.code",
    )
    .bind(entry_id)
    .bind(account_code)
    .fetch_all(pool)
    .await
    .map_err(db_err)?;
    Ok(rows
        .into_iter()
        .map(|row| JournalLine {
            id: row.get("id"),
            account_id: row.get("account_id"),
            account_code: row.get("account_code"),
            account_name: row.get("account_name"),
            debit_cents: row.get("debit_cents"),
            credit_cents: row.get("credit_cents"),
            memo: row.get("memo"),
            location_id: row.get("location_id"),
            customer_id: row.get("customer_id"),
            product_id: row.get("product_id"),
            staff_id: row.get("staff_id"),
        })
        .collect())
}

pub async fn fetch_entry(pool: &PgPool, entry_id: Uuid) -> ApiResult<JournalEntry> {
    let sql = format!("{ENTRY_SQL} WHERE e.id = $1");
    let row = sqlx::query(&sql)
        .bind(entry_id)
        .fetch_optional(pool)
        .await
        .map_err(db_err)?;
    let row = row.ok_or_else(|| not_found("Journal entry not found"))?;
    Ok(JournalEntry {
        id: row.get("id"),
        entry_no: row.get("entry_no"),
        entry_date: row.get("entry_date"),
        period_id: row.get("period_id"),
        period_name: row.get("period_name"),
        source_type: row.get("source_type"),
        source_id: row.get("source_id"),
        kind: row.get("kind"),
        reversal_of_id: row.get("reversal_of_id"),
        memo: row.get("memo"),
        posted_by: row.get("posted_by"),
        posted_by_name: row.get("posted_by_name"),
        created_at: row.get("created_at"),
        lines: journal_lines_for(pool, entry_id, None).await?,
    })
}

// ---------------------------------------------------------------------------
// Sale posting
// ---------------------------------------------------------------------------

/// Posts the journal for an existing sale inside the caller's transaction.
/// Safe to call repeatedly; the second call is a no-op.
pub async fn post_sale_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    sale_id: Uuid,
    posted_by: Option<Uuid>,
) -> ApiResult<Option<PostedEntry>> {
    let row = sqlx::query(
        "SELECT s.date_and_time, s.location_id, s.customer_id, s.receipt_number, s.status, \
                s.journal_entry_id FROM sales s WHERE s.id = $1 FOR UPDATE",
    )
    .bind(sale_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_err)?;
    let row = row.ok_or_else(|| not_found("Sale not found"))?;
    if row.get::<Option<Uuid>, _>("journal_entry_id").is_some() {
        return Ok(None);
    }
    if row.get::<String, _>("status") != "posted" {
        return Err(bad_request("Only posted sales can be journalised"));
    }
    let location_id: Uuid = row.get("location_id");
    let customer_id: Option<Uuid> = row.get("customer_id");
    let date_and_time: DateTime<Utc> = row.get("date_and_time");
    let receipt: String = row.get("receipt_number");

    let items = sqlx::query(
        "SELECT COALESCE(SUM(gross_cents), 0)::BIGINT AS gross, \
                COALESCE(SUM(net_cents), 0)::BIGINT AS net, \
                COALESCE(SUM(discount), 0)::BIGINT AS discount, \
                COALESCE(SUM(cost_total_cents), 0)::BIGINT AS cost \
           FROM sale_items WHERE sale_id = $1 AND voided_at IS NULL",
    )
    .bind(sale_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(db_err)?;

    let tax_rows = sqlx::query(
        "SELECT a.code AS account_code, SUM(t.amount_cents)::BIGINT AS amount \
           FROM sale_item_taxes t \
           JOIN sale_items i ON i.id = t.sale_item_id \
           JOIN accounts a ON a.id = t.account_id \
          WHERE i.sale_id = $1 AND i.voided_at IS NULL \
          GROUP BY a.code HAVING SUM(t.amount_cents) <> 0",
    )
    .bind(sale_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(db_err)?;

    let payment_rows = sqlx::query(
        "SELECT method_code, SUM(amount_cents)::BIGINT AS amount FROM payments \
          WHERE sale_id = $1 GROUP BY method_code HAVING SUM(amount_cents) <> 0",
    )
    .bind(sale_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(db_err)?;

    let gross_cents: i64 = items.get("gross");
    let mut settlements: Vec<(String, i64)> = payment_rows
        .iter()
        .map(|row| (row.get("method_code"), row.get("amount")))
        .collect();
    // A sale with no recorded tender was rung up as a cash sale, matching how new sales
    // default when the client sends no payment detail.
    if settlements.is_empty() && gross_cents > 0 {
        settlements.push(("cash".to_string(), gross_cents));
    }

    let posting = SalePosting {
        gross_cents,
        discount_cents: items.get("discount"),
        net_cents: items.get("net"),
        tax_lines: tax_rows
            .iter()
            .map(|row| (row.get("account_code"), row.get("amount")))
            .collect(),
        cost_cents: items.get("cost"),
        settlements,
    };
    let lines = sale_lines(tx, &posting, Some(location_id), customer_id).await?;
    let memo = if receipt.is_empty() {
        format!("Sale {sale_id}")
    } else {
        format!("Sale {receipt}")
    };
    let settings = load_settings_tx(tx).await?;
    let entry_date = business_date(tx, date_and_time, &settings.timezone).await?;
    let posted = post_entry(
        tx,
        entry_date,
        PostingSource::Sale,
        sale_id,
        "original",
        None,
        &memo,
        posted_by,
        &lines,
    )
    .await?;
    if let Some(entry) = posted {
        sqlx::query("UPDATE sales SET journal_entry_id = $1 WHERE id = $2")
            .bind(entry.id)
            .bind(sale_id)
            .execute(&mut **tx)
            .await
            .map_err(db_err)?;
    }
    Ok(posted)
}

/// Reverses a sale's journal. Used when a sale is voided.
pub async fn reverse_sale_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    sale_id: Uuid,
    reason: &str,
    posted_by: Option<Uuid>,
) -> ApiResult<Option<PostedEntry>> {
    let row = sqlx::query(
        "SELECT journal_entry_id, reversal_entry_id FROM sales WHERE id = $1 FOR UPDATE",
    )
    .bind(sale_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_err)?;
    let row = row.ok_or_else(|| not_found("Sale not found"))?;
    if row.get::<Option<Uuid>, _>("reversal_entry_id").is_some() {
        return Ok(None);
    }
    let Some(original) = row.get::<Option<Uuid>, _>("journal_entry_id") else {
        return Ok(None);
    };

    let original_row = sqlx::query("SELECT entry_date FROM journal_entries WHERE id = $1")
        .bind(original)
        .fetch_one(&mut **tx)
        .await
        .map_err(db_err)?;
    let lines = journal_lines_for_tx(tx, original).await?;
    let reversed = reverse_lines(&lines);
    let entry_date: NaiveDate = original_row.get("entry_date");
    let memo = if reason.trim().is_empty() {
        "Sale voided".to_string()
    } else {
        format!("Sale voided: {}", reason.trim())
    };
    let posted = post_entry(
        tx,
        entry_date,
        PostingSource::SaleReversal,
        sale_id,
        "reversal",
        Some(original),
        &memo,
        posted_by,
        &reversed,
    )
    .await?;
    if let Some(entry) = posted {
        sqlx::query("UPDATE sales SET reversal_entry_id = $1 WHERE id = $2")
            .bind(entry.id)
            .bind(sale_id)
            .execute(&mut **tx)
            .await
            .map_err(db_err)?;
    }
    Ok(posted)
}

async fn journal_lines_for_tx(
    tx: &mut Transaction<'_, Postgres>,
    entry_id: Uuid,
) -> ApiResult<Vec<PostingLine>> {
    let rows = sqlx::query(
        "SELECT a.code, l.debit_cents, l.credit_cents, l.memo, l.location_id, l.customer_id, \
                l.product_id, l.staff_id \
           FROM journal_lines l JOIN accounts a ON a.id = l.account_id \
          WHERE l.entry_id = $1 ORDER BY a.code",
    )
    .bind(entry_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(db_err)?;
    Ok(rows
        .into_iter()
        .map(|row| PostingLine {
            account_code: row.get("code"),
            debit_cents: row.get("debit_cents"),
            credit_cents: row.get("credit_cents"),
            memo: row.get("memo"),
            location_id: row.get("location_id"),
            customer_id: row.get("customer_id"),
            product_id: row.get("product_id"),
            staff_id: row.get("staff_id"),
        })
        .collect())
}

// ---------------------------------------------------------------------------
// Handlers
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
pub struct DateRangeQuery {
    pub start_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
    pub as_of: Option<NaiveDate>,
}

#[derive(Deserialize)]
pub struct JournalQuery {
    pub start_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
    pub account_code: Option<String>,
    pub source_type: Option<String>,
    pub page: Option<i64>,
    pub limit: Option<i64>,
}

/// Shared guard used by the accounting routes.
pub fn require_finance(claims: &Claims) -> Result<(), (StatusCode, String)> {
    let allowed = shared::models::StaffRole::from_str(&claims.role)
        .map(|role| role.can_access_accounting())
        .unwrap_or(false);
    if allowed {
        Ok(())
    } else {
        Err((StatusCode::FORBIDDEN, "Finance access required".to_string()))
    }
}

fn require_admin_api(claims: &Claims) -> ApiResult<()> {
    require_admin(claims).map_err(|status| (status, "Admin access required".to_string()))
}

#[utoipa::path(get, path = "/api/accounting/accounts", tag = "Accounting",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "Chart of accounts", body = [Account])))]
pub async fn get_accounts(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
) -> ApiResult<Json<Vec<Account>>> {
    require_finance(&claims)?;
    Ok(Json(list_accounts(&state.db).await?))
}

#[utoipa::path(get, path = "/api/accounting/summary", tag = "Accounting",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "Accounting overview", body = AccountingSummary)))]
pub async fn get_summary(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
) -> ApiResult<Json<AccountingSummary>> {
    require_finance(&claims)?;
    Ok(Json(summary(&state.db).await?))
}

#[utoipa::path(get, path = "/api/accounting/trial-balance", tag = "Accounting",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "Trial balance", body = TrialBalance)))]
pub async fn get_trial_balance(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Query(query): Query<DateRangeQuery>,
) -> ApiResult<Json<TrialBalance>> {
    require_finance(&claims)?;
    let (start, end) = resolve_range(&state.db, query.start_date, query.end_date).await?;
    Ok(Json(trial_balance(&state.db, start, end).await?))
}

#[utoipa::path(get, path = "/api/accounting/profit-and-loss", tag = "Accounting",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "Profit and loss", body = ProfitAndLoss)))]
pub async fn get_profit_and_loss(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Query(query): Query<DateRangeQuery>,
) -> ApiResult<Json<ProfitAndLoss>> {
    require_finance(&claims)?;
    let (start, end) = resolve_range(&state.db, query.start_date, query.end_date).await?;
    Ok(Json(profit_and_loss(&state.db, start, end).await?))
}

#[utoipa::path(get, path = "/api/accounting/balance-sheet", tag = "Accounting",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "Balance sheet", body = BalanceSheet)))]
pub async fn get_balance_sheet(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Query(query): Query<DateRangeQuery>,
) -> ApiResult<Json<BalanceSheet>> {
    require_finance(&claims)?;
    let as_of = match query.as_of {
        Some(date) => date,
        None => today(&state.db).await?,
    };
    Ok(Json(balance_sheet(&state.db, as_of).await?))
}

async fn resolve_range(
    pool: &PgPool,
    start: Option<NaiveDate>,
    end: Option<NaiveDate>,
) -> ApiResult<(NaiveDate, NaiveDate)> {
    if let (Some(start), Some(end)) = (start, end) {
        return Ok((start, end));
    }
    let day = today(pool).await?;
    let (_, _, period_start, period_end) = current_period(pool, day).await?;
    Ok((start.unwrap_or(period_start), end.unwrap_or(period_end)))
}

#[utoipa::path(get, path = "/api/accounting/journal", tag = "Accounting",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "Journal entries", body = [JournalEntry])))]
pub async fn list_journal(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Query(query): Query<JournalQuery>,
) -> ApiResult<Json<Vec<JournalEntry>>> {
    require_finance(&claims)?;
    let limit = query.limit.unwrap_or(50).clamp(1, 200);
    let page = query.page.unwrap_or(1).max(1);
    let offset = (page - 1) * limit;
    let sql = format!(
        "{ENTRY_SQL} WHERE ($1::date IS NULL OR e.entry_date >= $1) \
           AND ($2::date IS NULL OR e.entry_date <= $2) \
           AND ($3::text IS NULL OR e.source_type = $3) \
         ORDER BY e.entry_no DESC LIMIT $4 OFFSET $5"
    );
    let rows = sqlx::query(&sql)
        .bind(query.start_date)
        .bind(query.end_date)
        .bind(&query.source_type)
        .bind(limit)
        .bind(offset)
        .fetch_all(&state.db)
        .await
        .map_err(db_err)?;

    let mut entries = Vec::with_capacity(rows.len());
    for row in rows {
        let id: Uuid = row.get("id");
        let lines = journal_lines_for(&state.db, id, query.account_code.as_deref()).await?;
        if lines.is_empty() {
            continue;
        }
        entries.push(JournalEntry {
            id,
            entry_no: row.get("entry_no"),
            entry_date: row.get("entry_date"),
            period_id: row.get("period_id"),
            period_name: row.get("period_name"),
            source_type: row.get("source_type"),
            source_id: row.get("source_id"),
            kind: row.get("kind"),
            reversal_of_id: row.get("reversal_of_id"),
            memo: row.get("memo"),
            posted_by: row.get("posted_by"),
            posted_by_name: row.get("posted_by_name"),
            created_at: row.get("created_at"),
            lines,
        });
    }
    Ok(Json(entries))
}

#[utoipa::path(get, path = "/api/accounting/periods", tag = "Accounting",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "Fiscal periods", body = [FiscalPeriod])))]
pub async fn get_periods(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
) -> ApiResult<Json<Vec<FiscalPeriod>>> {
    require_finance(&claims)?;
    Ok(Json(list_periods(&state.db).await?))
}

#[utoipa::path(get, path = "/api/accounting/payment-methods", tag = "Accounting",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "Payment methods", body = [PaymentMethod])))]
pub async fn get_payment_methods(
    State(state): State<AppState>,
    Extension(_claims): Extension<Claims>,
) -> ApiResult<Json<Vec<PaymentMethod>>> {
    Ok(Json(list_payment_methods(&state.db).await?))
}

#[utoipa::path(get, path = "/api/accounting/tax-codes", tag = "Accounting",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "Tax codes", body = [TaxCode])))]
pub async fn get_tax_codes(
    State(state): State<AppState>,
    Extension(_claims): Extension<Claims>,
) -> ApiResult<Json<Vec<TaxCode>>> {
    Ok(Json(list_tax_codes(&state.db).await?))
}

#[utoipa::path(put, path = "/api/accounting/settings", tag = "Accounting",
    security(("bearer_auth" = [])),
    request_body = AccountingSettingsInput,
    responses((status = 200, description = "Updated accounting settings", body = AccountingSummary),
              (status = 409, description = "Sales are still unposted")))]
pub async fn update_settings(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Json(input): Json<AccountingSettingsInput>,
) -> ApiResult<Json<AccountingSummary>> {
    require_admin_api(&claims)?;
    if let Some(month) = input.fiscal_year_start_month {
        if !(1..=12).contains(&month) {
            return Err(bad_request(
                "Fiscal year start month must be between 1 and 12",
            ));
        }
    }

    let mut tx = state.db.begin().await.map_err(db_err)?;
    let current_go_live: Option<NaiveDate> =
        sqlx::query_scalar("SELECT go_live_date FROM accounting_settings WHERE id")
            .fetch_optional(&mut *tx)
            .await
            .map_err(db_err)?
            .flatten();
    let effective_go_live = input.go_live_date.or(current_go_live);
    if input.posting_enabled {
        // Without a start date the ledger would be asked to absorb every historical sale.
        if effective_go_live.is_none() {
            return Err(bad_request(
                "Set the go-live date before enabling posting",
            ));
        }
        let unposted: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sales WHERE journal_entry_id IS NULL AND status = 'posted' \
                AND date_and_time::date >= COALESCE((SELECT go_live_date FROM accounting_settings WHERE id), '0001-01-01')",
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(db_err)?;
        if unposted > 0 {
            return Err(conflict(format!(
                "{unposted} sales are not posted yet; run the catch-up before enabling posting"
            )));
        }
    }
    sqlx::query(
        // Both the go-live date and the fiscal year start are facts about the books, so
        // omitting them keeps the stored value instead of resetting it.
        "UPDATE accounting_settings SET posting_enabled = $1, \
                go_live_date = COALESCE($2, go_live_date), \
                fiscal_year_start_month = COALESCE($3, fiscal_year_start_month), \
                updated_at = now(), updated_by = $4 WHERE id",
    )
    .bind(input.posting_enabled)
    .bind(effective_go_live)
    .bind(input.fiscal_year_start_month)
    .bind(claims.sub.parse::<Uuid>().ok())
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    tx.commit().await.map_err(db_err)?;
    Ok(Json(summary(&state.db).await?))
}

#[utoipa::path(post, path = "/api/accounting/manual-journal", tag = "Accounting",
    security(("bearer_auth" = [])),
    request_body = ManualJournalInput,
    responses((status = 201, description = "Posted entry", body = JournalEntry)))]
pub async fn post_manual_journal(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Json(input): Json<ManualJournalInput>,
) -> ApiResult<(StatusCode, Json<JournalEntry>)> {
    require_admin_api(&claims)?;
    if input.memo.trim().is_empty() {
        return Err(bad_request("A memo describing the journal is required"));
    }
    if input.lines.len() < 2 {
        return Err(bad_request("A journal needs at least two lines"));
    }
    let lines: Vec<PostingLine> = input
        .lines
        .iter()
        .map(|line| PostingLine {
            account_code: line.account_code.clone(),
            debit_cents: line.debit_cents,
            credit_cents: line.credit_cents,
            memo: line.memo.clone(),
            location_id: None,
            customer_id: None,
            product_id: None,
            staff_id: None,
        })
        .collect();

    let mut tx = state.db.begin().await.map_err(db_err)?;
    let posted = post_entry(
        &mut tx,
        input.entry_date,
        PostingSource::Manual,
        Uuid::new_v4(),
        "original",
        None,
        input.memo.trim(),
        claims.sub.parse::<Uuid>().ok(),
        &lines,
    )
    .await?;
    tx.commit().await.map_err(db_err)?;
    let entry = posted.ok_or_else(|| bad_request("Journal entry has no value"))?;
    Ok((
        StatusCode::CREATED,
        Json(fetch_entry(&state.db, entry.id).await?),
    ))
}

#[utoipa::path(post, path = "/api/accounting/opening-balances", tag = "Accounting",
    security(("bearer_auth" = [])),
    request_body = OpeningBalanceInput,
    responses((status = 201, description = "Posted opening entry", body = JournalEntry)))]
pub async fn post_opening_balances(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Json(input): Json<OpeningBalanceInput>,
) -> ApiResult<(StatusCode, Json<JournalEntry>)> {
    require_admin_api(&claims)?;
    if input.lines.is_empty() {
        return Err(bad_request("Provide at least one opening balance line"));
    }
    let settings = load_settings(&state.db).await?;
    let entry_date = input
        .entry_date
        .or(settings.go_live_date)
        .ok_or_else(|| bad_request("Set the go-live date before posting opening balances"))?;

    let mut lines: Vec<PostingLine> = input
        .lines
        .iter()
        .map(|line| PostingLine {
            account_code: line.account_code.clone(),
            debit_cents: line.debit_cents,
            credit_cents: line.credit_cents,
            memo: Some("Opening balance".to_string()),
            location_id: None,
            customer_id: None,
            product_id: None,
            staff_id: None,
        })
        .collect();
    let (debit, credit) = totals(&lines);
    // Any difference is parked in opening balance equity, exactly as an accountant would.
    if debit > credit {
        lines.push(PostingLine::credit(
            accounts::OPENING_EQUITY,
            debit - credit,
        ));
    } else if credit > debit {
        lines.push(PostingLine::debit(
            accounts::OPENING_EQUITY,
            credit - debit,
        ));
    }

    let source_id = opening_balance_source_id(entry_date);
    let mut tx = state.db.begin().await.map_err(db_err)?;
    if let Some(existing) = sqlx::query(
        "SELECT entry_no FROM journal_entries WHERE source_type = $1 AND source_id = $2",
    )
    .bind(PostingSource::OpeningBalance.as_str())
    .bind(source_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(db_err)?
    {
        return Err(conflict(format!(
            "Opening balances for this fiscal year are already posted as entry #{}",
            existing.get::<i64, _>("entry_no")
        )));
    }
    let posted = post_entry(
        &mut tx,
        entry_date,
        PostingSource::OpeningBalance,
        source_id,
        "original",
        None,
        "Opening balances",
        claims.sub.parse::<Uuid>().ok(),
        &lines,
    )
    .await?;
    tx.commit().await.map_err(db_err)?;
    let entry = posted.ok_or_else(|| bad_request("Opening balances have no value"))?;
    Ok((
        StatusCode::CREATED,
        Json(fetch_entry(&state.db, entry.id).await?),
    ))
}

/// Opens the books on the go-live date for a freshly seeded install: posts the starting
/// inventory as capital, journals the seeded sales, then enables posting. Everything runs
/// in one transaction, so a failure leaves the ledger exactly as it was and the go-live
/// card can be used instead.
pub async fn seed_opening_books(pool: &PgPool) -> ApiResult<bool> {
    let mut tx = pool.begin().await.map_err(db_err)?;

    // Locks the settings row so two replicas booting at once cannot both seed.
    let row = sqlx::query(
        "SELECT go_live_date, posting_enabled FROM accounting_settings WHERE id FOR UPDATE",
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(db_err)?;
    let Some(row) = row else {
        return Ok(false);
    };
    let Some(go_live) = row.get::<Option<NaiveDate>, _>("go_live_date") else {
        return Ok(false);
    };
    if row.get::<bool, _>("posting_enabled") {
        return Ok(false);
    }
    let entries: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM journal_entries")
        .fetch_one(&mut *tx)
        .await
        .map_err(db_err)?;
    if entries > 0 {
        return Ok(false);
    }

    // Same predicate as the catch-up, so the cost capitalised is exactly the cost relieved.
    let sale_ids: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM sales WHERE journal_entry_id IS NULL AND status = 'posted' \
            AND date_and_time::date >= $1 ORDER BY date_and_time",
    )
    .bind(go_live)
    .fetch_all(&mut *tx)
    .await
    .map_err(db_err)?;

    let pending_cost: i64 = if sale_ids.is_empty() {
        0
    } else {
        sqlx::query_scalar(
            "SELECT COALESCE(SUM(cost_total_cents), 0)::BIGINT FROM sale_items \
              WHERE voided_at IS NULL AND sale_id = ANY($1)",
        )
        .bind(&sale_ids)
        .fetch_one(&mut *tx)
        .await
        .map_err(db_err)?
    };
    let stock_value: i64 =
        sqlx::query_scalar("SELECT COALESCE(SUM(value_cents), 0)::BIGINT FROM stock_levels")
            .fetch_one(&mut *tx)
            .await
            .map_err(db_err)?;
    let poster: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM staff WHERE role = 'admin' ORDER BY staff_id LIMIT 1")
            .fetch_optional(&mut *tx)
            .await
            .map_err(db_err)?;

    // Opening inventory is the pre-sale value: the demo sales are journalised below, and
    // capitalising only the current value would let COGS push the ledger below the
    // stock subledger.
    let opening = stock_value + pending_cost;
    let mut lines = Vec::new();
    if opening > 0 {
        lines.push(PostingLine::debit(accounts::INVENTORY, opening).with_memo("Opening stock"));
        lines.push(
            PostingLine::credit(accounts::OPENING_EQUITY, opening).with_memo("Capital introduced"),
        );
    }
    post_entry(
        &mut tx,
        go_live,
        PostingSource::OpeningBalance,
        opening_balance_source_id(go_live),
        "original",
        None,
        "Opening balances",
        poster,
        &lines,
    )
    .await?;

    for sale_id in &sale_ids {
        post_sale_in_tx(&mut tx, *sale_id, poster).await?;
    }

    // Enabled last: a half-open ledger is impossible.
    sqlx::query(
        "UPDATE accounting_settings SET posting_enabled = TRUE, updated_at = now() WHERE id",
    )
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    tx.commit().await.map_err(db_err)?;
    Ok(true)
}

#[utoipa::path(post, path = "/api/accounting/post-pending", tag = "Accounting",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "Catch-up result", body = PostPendingResult)))]
pub async fn post_pending(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
) -> ApiResult<Json<PostPendingResult>> {
    require_admin_api(&claims)?;
    if load_settings(&state.db).await?.go_live_date.is_none() {
        // Without a start date the catch-up would ingest every sale ever recorded.
        return Err(bad_request(
            "Set the go-live date before running the posting catch-up",
        ));
    }
    let ids: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM sales WHERE journal_entry_id IS NULL AND status = 'posted' \
            AND date_and_time::date >= COALESCE((SELECT go_live_date FROM accounting_settings WHERE id), '0001-01-01') \
          ORDER BY date_and_time LIMIT 500",
    )
    .fetch_all(&state.db)
    .await
    .map_err(db_err)?;

    let mut result = PostPendingResult {
        posted: 0,
        failed: 0,
        errors: Vec::new(),
    };
    for sale_id in ids {
        let mut tx = state.db.begin().await.map_err(db_err)?;
        match post_sale_in_tx(&mut tx, sale_id, claims.sub.parse::<Uuid>().ok()).await {
            Ok(_) => {
                tx.commit().await.map_err(db_err)?;
                result.posted += 1;
            }
            Err((_, message)) => {
                result.failed += 1;
                if result.errors.len() < 10 {
                    result.errors.push(format!("{sale_id}: {message}"));
                }
            }
        }
    }
    Ok(Json(result))
}

#[utoipa::path(get, path = "/api/accounting/periods/{name}/checklist", tag = "Accounting",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "Close checklist", body = PeriodCloseChecklist)))]
pub async fn get_close_checklist(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Path(name): Path<String>,
) -> ApiResult<Json<PeriodCloseChecklist>> {
    require_finance(&claims)?;
    let period = load_period(&state.db, &name).await?;

    let unposted_sales: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM sales s WHERE s.journal_entry_id IS NULL AND s.status = 'posted' \
            AND s.date_and_time::date BETWEEN $1 AND $2 \
            AND s.date_and_time::date >= COALESCE((SELECT go_live_date FROM accounting_settings WHERE id), '0001-01-01')",
    )
    .bind(period.start_date)
    .bind(period.end_date)
    .fetch_one(&state.db)
    .await
    .map_err(db_err)?;

    // Balance is enforced by a deferred constraint trigger; this is a safety echo.
    let unbalanced_entries: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM ( \
             SELECT e.id FROM journal_entries e JOIN journal_lines l ON l.entry_id = e.id \
              WHERE e.period_id = $1 GROUP BY e.id \
             HAVING SUM(l.debit_cents) <> SUM(l.credit_cents) \
         ) AS bad",
    )
    .bind(period.id)
    .fetch_one(&state.db)
    .await
    .map_err(db_err)?;

    Ok(Json(PeriodCloseChecklist {
        period: name,
        unposted_sales,
        unbalanced_entries,
        draft_entries: 0,
        can_close: unposted_sales == 0 && unbalanced_entries == 0,
    }))
}

async fn load_period(pool: &PgPool, name: &str) -> ApiResult<FiscalPeriod> {
    let sql = format!("{PERIOD_SQL} WHERE p.name = $1");
    let row = sqlx::query(&sql)
        .bind(name)
        .fetch_optional(pool)
        .await
        .map_err(db_err)?;
    row.map(|row| period_from_row(&row))
        .ok_or_else(|| not_found("Fiscal period not found"))
}

#[utoipa::path(post, path = "/api/accounting/periods/{name}/close", tag = "Accounting",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "Closed period", body = FiscalPeriod),
              (status = 409, description = "Checklist not satisfied")))]
pub async fn close_period(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Path(name): Path<String>,
) -> ApiResult<Json<FiscalPeriod>> {
    require_admin_api(&claims)?;
    let mut tx = state.db.begin().await.map_err(db_err)?;
    let row = sqlx::query(
        "SELECT id, start_date, end_date, status FROM fiscal_periods WHERE name = $1 FOR UPDATE",
    )
    .bind(&name)
    .fetch_optional(&mut *tx)
    .await
    .map_err(db_err)?;
    let row = row.ok_or_else(|| not_found("Fiscal period not found"))?;
    if row.get::<String, _>("status") == "closed" {
        return Err(conflict("Fiscal period is already closed"));
    }
    let period_id: Uuid = row.get("id");
    let unposted: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM sales s WHERE s.journal_entry_id IS NULL AND s.status = 'posted' \
            AND s.date_and_time::date BETWEEN $1 AND $2 \
            AND s.date_and_time::date >= COALESCE((SELECT go_live_date FROM accounting_settings WHERE id), '0001-01-01')",
    )
    .bind(row.get::<NaiveDate, _>("start_date"))
    .bind(row.get::<NaiveDate, _>("end_date"))
    .fetch_one(&mut *tx)
    .await
    .map_err(db_err)?;
    if unposted > 0 {
        return Err(conflict(format!(
            "{unposted} sales in this period are not posted yet"
        )));
    }
    sqlx::query(
        "UPDATE fiscal_periods SET status = 'closed', closed_at = now(), closed_by = $2 WHERE id = $1",
    )
    .bind(period_id)
    .bind(claims.sub.parse::<Uuid>().ok())
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    tx.commit().await.map_err(db_err)?;
    Ok(Json(load_period(&state.db, &name).await?))
}

#[utoipa::path(post, path = "/api/accounting/periods/{name}/reopen", tag = "Accounting",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "Reopened period", body = FiscalPeriod)))]
pub async fn reopen_period(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Path(name): Path<String>,
) -> ApiResult<Json<FiscalPeriod>> {
    require_admin_api(&claims)?;
    let result = sqlx::query(
        "UPDATE fiscal_periods SET status = 'open', closed_at = NULL, closed_by = NULL \
          WHERE name = $1 AND status = 'closed'",
    )
    .bind(&name)
    .execute(&state.db)
    .await
    .map_err(db_err)?;
    if result.rows_affected() == 0 {
        return Err(conflict("Fiscal period is not closed"));
    }
    Ok(Json(load_period(&state.db, &name).await?))
}

#[utoipa::path(get, path = "/api/accounting/reconciliation", tag = "Accounting",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "Subledger reconciliation", body = ReconciliationReport)))]
pub async fn get_reconciliation(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Query(query): Query<DateRangeQuery>,
) -> ApiResult<Json<ReconciliationReport>> {
    require_finance(&claims)?;
    let as_of = match query.as_of {
        Some(date) => date,
        None => today(&state.db).await?,
    };

    let ledger_inventory: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(l.debit_cents - l.credit_cents), 0)::BIGINT FROM journal_lines l \
           JOIN accounts a ON a.id = l.account_id JOIN journal_entries e ON e.id = l.entry_id \
          WHERE a.code = $1 AND e.entry_date <= $2",
    )
    .bind(accounts::INVENTORY)
    .bind(as_of)
    .fetch_one(&state.db)
    .await
    .map_err(db_err)?;
    let stock_value: i64 =
        sqlx::query_scalar("SELECT COALESCE(SUM(value_cents), 0)::BIGINT FROM stock_levels")
            .fetch_one(&state.db)
            .await
            .map_err(db_err)?;

    let ledger_receivable: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(l.debit_cents - l.credit_cents), 0)::BIGINT FROM journal_lines l \
           JOIN accounts a ON a.id = l.account_id JOIN journal_entries e ON e.id = l.entry_id \
          WHERE a.code = $1 AND e.entry_date <= $2",
    )
    .bind(accounts::RECEIVABLE)
    .bind(as_of)
    .fetch_one(&state.db)
    .await
    .map_err(db_err)?;
    let unpaid_sales: i64 = sqlx::query_scalar(
        // Sales without a recorded tender are treated as fully settled in cash, matching
        // the posting rule, so they never appear as receivables here.
        "SELECT COALESCE(SUM(GREATEST(s.total_cents - p.paid, 0)), 0)::BIGINT \
           FROM sales s JOIN ( \
                SELECT sale_id, SUM(amount_cents) AS paid FROM payments GROUP BY sale_id \
           ) p ON p.sale_id = s.id \
          WHERE s.status = 'posted' AND s.date_and_time::date <= $1 \
            AND s.date_and_time::date >= COALESCE((SELECT go_live_date FROM accounting_settings WHERE id), '0001-01-01')",
    )
    .bind(as_of)
    .fetch_one(&state.db)
    .await
    .map_err(db_err)?;

    let rows = vec![
        ReconciliationRow {
            account_code: accounts::INVENTORY.to_string(),
            account_name: "Inventory".to_string(),
            ledger_balance_cents: ledger_inventory,
            source_balance_cents: stock_value,
            difference_cents: ledger_inventory - stock_value,
        },
        ReconciliationRow {
            account_code: accounts::RECEIVABLE.to_string(),
            account_name: "Accounts Receivable".to_string(),
            ledger_balance_cents: ledger_receivable,
            source_balance_cents: unpaid_sales,
            difference_cents: ledger_receivable - unpaid_sales,
        },
    ];
    let all_reconciled = rows.iter().all(|row| row.difference_cents == 0);
    Ok(Json(ReconciliationReport {
        as_of,
        rows,
        all_reconciled,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ghana_components() -> Vec<TaxComponentRate> {
        vec![
            TaxComponentRate {
                name: "NHIL".into(),
                rate_bps: 250,
                basis: "net".into(),
                account_code: "2110".into(),
            },
            TaxComponentRate {
                name: "GETFund".into(),
                rate_bps: 250,
                basis: "net".into(),
                account_code: "2120".into(),
            },
            TaxComponentRate {
                name: "COVID-19 Levy".into(),
                rate_bps: 100,
                basis: "net".into(),
                account_code: "2130".into(),
            },
            TaxComponentRate {
                name: "VAT".into(),
                rate_bps: 1500,
                basis: "net_plus_prior".into(),
                account_code: "2100".into(),
            },
        ]
    }

    #[test]
    fn tax_inclusive_split_adds_back_to_the_gross() {
        let breakdown = extract_tax(10_000, &ghana_components());
        assert_eq!(breakdown.net_cents, 8_203);
        assert_eq!(breakdown.net_cents + breakdown.tax_cents, 10_000);
        assert_eq!(breakdown.parts.iter().map(|(_, amount)| amount).sum::<i64>(), breakdown.tax_cents);
        let vat = breakdown
            .parts
            .iter()
            .find(|(component, _)| component.name == "VAT")
            .map(|(_, amount)| *amount)
            .unwrap_or_default();
        assert!((1_303..=1_305).contains(&vat), "unexpected VAT {vat}");
    }

    #[test]
    fn tax_split_holds_for_awkward_amounts() {
        for gross in [1i64, 7, 99, 333, 1_234, 12_345, 999_999] {
            let breakdown = extract_tax(gross, &ghana_components());
            assert_eq!(
                breakdown.net_cents + breakdown.tax_cents,
                gross,
                "gross {gross} did not split exactly"
            );
            assert!(breakdown.net_cents >= 0);
        }
    }

    #[test]
    fn no_components_means_no_tax() {
        let breakdown = extract_tax(5_000, &[]);
        assert_eq!(breakdown.net_cents, 5_000);
        assert_eq!(breakdown.tax_cents, 0);
        assert!(breakdown.parts.is_empty());
    }

    #[test]
    fn reversals_swap_debit_and_credit() {
        let lines = vec![
            PostingLine::debit("1000", 500).with_memo("cash"),
            PostingLine::credit("4000", 500),
        ];
        let reversed = reverse_lines(&lines);
        assert_eq!(totals(&lines), (500, 500));
        assert_eq!(totals(&reversed).0, totals(&lines).1);
        assert_eq!(reversed[0].credit_cents, 500);
        assert_eq!(reversed[1].debit_cents, 500);
    }

    #[test]
    fn adjustments_stay_balanced_in_both_directions() {
        for delta in [-700i64, 0, 700] {
            let lines = adjustment_lines(delta, None, "shrinkage");
            let (debit, credit) = totals(&lines);
            assert_eq!(debit, credit, "delta {delta} unbalanced");
            if delta == 0 {
                assert!(lines.is_empty());
            }
        }
    }

    #[test]
    fn unbalanced_entries_are_rejected_before_touching_the_database() {
        let lines = vec![
            PostingLine::debit("1000", 500),
            PostingLine::credit("4000", 400),
        ];
        assert!(assert_balanced(&lines).is_err());
    }

    #[test]
    fn zero_value_lines_are_rejected() {
        let lines = vec![
            PostingLine::debit("1000", 500),
            PostingLine::credit("4000", 500),
            PostingLine::debit("1200", 0),
        ];
        assert!(assert_balanced(&lines).is_err());
    }

    #[test]
    fn opening_balance_source_id_is_one_per_fiscal_year() {
        let first = NaiveDate::from_ymd_opt(2026, 1, 5).unwrap();
        let later = NaiveDate::from_ymd_opt(2026, 11, 30).unwrap();
        let next_year = NaiveDate::from_ymd_opt(2027, 1, 5).unwrap();

        assert_eq!(opening_balance_source_id(first), opening_balance_source_id(later));
        assert_ne!(opening_balance_source_id(first), opening_balance_source_id(next_year));
    }

    #[test]
    fn negative_amounts_are_rejected() {
        let lines = vec![
            PostingLine::debit("1000", -500),
            PostingLine::credit("4000", -500),
        ];
        assert!(assert_balanced(&lines).is_err());
    }
}
