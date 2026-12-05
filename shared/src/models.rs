use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::str::FromStr;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Clone, Serialize, Deserialize, ToSchema)]
pub struct Product {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub price_cents: i64,
    pub cost_cents: i64,
    pub stock: i64,
    pub product_type: ProductType,
    pub tax_code_id: Option<Uuid>,
    #[schema(no_recursion)]
    pub details: Vec<ProductDetails>,
}

impl std::fmt::Display for Product {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name)
    }
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct ProductInput {
    pub name: String,
    pub description: String,
    pub price_cents: i64,
    #[serde(default)]
    pub cost_cents: i64,
    pub stock: i64,
    pub product_type: ProductType,
    #[serde(default)]
    pub tax_code_id: Option<Uuid>,
    #[schema(no_recursion)]
    pub details: Vec<ProductDetailsInput>,
}

#[derive(Clone, Serialize, Deserialize, ToSchema)]
pub struct ProductDetails {
    pub product_id: Uuid,
    pub detail_name: String,
    pub detail_value: String,
}

#[derive(Clone, Serialize, Deserialize, ToSchema)]
pub struct ProductDetailsInput {
    pub detail_name: String,
    pub detail_value: String,
}

#[derive(Clone, Serialize, Deserialize, ToSchema, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProductType {
    PhysicalGood,
    Service,
}

impl ProductType {
    pub fn as_str(&self) -> &'static str {
        match self {
            ProductType::PhysicalGood => "physical_good",
            ProductType::Service => "service",
        }
    }
}

impl std::fmt::Display for ProductType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProductType::PhysicalGood => write!(f, "Physical Good"),
            ProductType::Service => write!(f, "Service"),
        }
    }
}

impl FromStr for ProductType {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "physical_good" => Ok(ProductType::PhysicalGood),
            "service" => Ok(ProductType::Service),
            _ => Err(()),
        }
    }
}

#[derive(Clone, Serialize, Deserialize, ToSchema)]
pub struct Customer {
    pub id: Uuid,
    pub first_name: String,
    pub last_name: String,
    pub middle_name: Option<String>,
    pub mobile_number: String,
    pub date_of_birth: NaiveDate,
    pub email: String,
    #[schema(no_recursion)]
    pub details: Vec<CustomerDetails>,
}

impl std::fmt::Display for Customer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}", self.first_name, self.last_name)
    }
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct CustomerInput {
    pub first_name: String,
    pub last_name: String,
    pub middle_name: Option<String>,
    pub mobile_number: String,
    pub date_of_birth: NaiveDate,
    pub email: String,
    #[schema(no_recursion)]
    pub details: Vec<CustomerDetailsInput>,
}

#[derive(Clone, Serialize, Deserialize, ToSchema)]
pub struct CustomerDetails {
    pub customer_id: Uuid,
    pub detail_name: String,
    pub detail_value: String,
}

#[derive(Clone, Serialize, Deserialize, ToSchema)]
pub struct CustomerDetailsInput {
    pub detail_name: String,
    pub detail_value: String,
}

#[derive(Clone, Serialize, Deserialize, ToSchema)]
pub struct UploadResponse {
    pub url: String,
}

#[derive(Clone, Serialize, Deserialize, ToSchema, Debug)]
pub struct SaleItem {
    pub id: Uuid,
    pub sale_id: Option<Uuid>, // New field, optional for now to support legacy items? Or should be linking to parent Sale.
    pub product_id: Uuid,
    pub customer_id: Option<Uuid>,
    pub date_of_sale: DateTime<Utc>,
    pub quantity: i64,
    pub discount: i64,
    pub total_cents: i64,
    pub total_resolved: i64, // Amount resolved in cents
    pub note: Option<String>,
    pub product_name: Option<String>,
    pub price_per_item: Option<i64>,
    #[serde(default)]
    pub tax_code_id: Option<Uuid>,
    #[serde(default)]
    pub gross_cents: i64,
    #[serde(default)]
    pub net_cents: i64,
    #[serde(default)]
    pub tax_cents: i64,
    #[serde(default)]
    pub unit_cost_cents: i64,
    #[serde(default)]
    pub cost_total_cents: i64,
    #[serde(default)]
    pub voided_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub replaces_item_id: Option<Uuid>,
}

impl std::fmt::Display for SaleItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(name) = &self.product_name {
            write!(f, "{}x {}", self.quantity, name)
        } else {
            write!(f, "{}x Product {}", self.quantity, self.product_id)
        }
    }
}

#[derive(Serialize, Deserialize, ToSchema, Debug)]
pub struct SaleItemInput {
    #[serde(default)]
    pub sale_id: Option<Uuid>,
    pub product_id: Uuid,
    #[serde(default)]
    pub customer_id: Option<Uuid>,
    pub date_of_sale: DateTime<Utc>,
    pub quantity: i64,
    #[serde(default)]
    pub discount: i64,
    #[serde(default)]
    pub total_cents: i64,
    #[serde(default)]
    pub total_resolved: i64,
    #[serde(default)]
    pub note: Option<String>,
    /// Optional price override; the product price is used when absent.
    #[serde(default)]
    pub unit_price_cents: Option<i64>,
}

#[derive(Clone, Serialize, Deserialize, ToSchema, Debug)]
#[serde(rename_all = "snake_case")]
pub enum SalesChannel {
    Mobile,
    Web,
}

impl std::fmt::Display for SalesChannel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            SalesChannel::Mobile => "mobile",
            SalesChannel::Web => "web",
        };
        write!(f, "{}", s)
    }
}

impl FromStr for SalesChannel {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "mobile" => Ok(SalesChannel::Mobile),
            "web" => Ok(SalesChannel::Web),
            _ => Err(()),
        }
    }
}

#[derive(Clone, Serialize, Deserialize, ToSchema, Debug)]
pub struct Sale {
    pub id: Uuid,
    pub customer_id: Option<Uuid>,
    pub date_and_time: DateTime<Utc>,
    pub sale_items: Vec<SaleItem>,
    pub total_cents: i64,
    pub discount: i64,
    pub total_resolved: i64,
    pub sales_channel: SalesChannel,
    pub staff_responsible: Uuid,
    pub company_branch: String,
    pub car_number: String,
    pub receipt_number: String,
    pub customer_name: Option<String>,
    pub staff_name: Option<String>,
    /// Store the sale was made at, for receipts and history.
    #[serde(default)]
    pub location_name: Option<String>,
    #[serde(default)]
    pub status: SaleStatus,
    #[serde(default)]
    pub invoice_number: String,
    #[serde(default)]
    pub journal_entry_id: Option<Uuid>,
    #[serde(default)]
    pub payments: Vec<Payment>,
    #[serde(default)]
    pub taxes: Vec<SaleTaxLine>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct SaleTaxLine {
    pub component_name: String,
    pub amount_cents: i64,
}

impl std::fmt::Display for Sale {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Sale #{}", self.receipt_number)
    }
}

#[derive(Serialize, Deserialize, ToSchema, Debug)]
pub struct SaleInput {
    #[serde(default)]
    pub customer_id: Option<Uuid>,
    /// Location the sale was made at. When absent, the staff member's assigned
    /// (or default) location is used.
    #[serde(default)]
    pub location_id: Option<Uuid>,
    pub date_and_time: DateTime<Utc>,
    pub sale_items: Vec<SaleItemInput>,
    /// Ignored: the server computes all money from product prices and the tax rules.
    #[serde(default)]
    pub total_cents: i64,
    #[serde(default)]
    pub discount: i64,
    #[serde(default)]
    pub total_resolved: i64,
    pub sales_channel: SalesChannel,
    pub staff_responsible: Uuid,
    #[serde(default)]
    pub company_branch: String,
    #[serde(default)]
    pub car_number: String,
    pub receipt_number: String,
    #[serde(default)]
    pub payments: Vec<PaymentInput>,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, Debug)]
#[serde(rename_all = "snake_case")]
pub enum StaffRole {
    Admin,
    Pos,
    Accountant,
}

impl StaffRole {
    pub fn as_str(&self) -> &'static str {
        match self {
            StaffRole::Admin => "admin",
            StaffRole::Pos => "pos",
            StaffRole::Accountant => "accountant",
        }
    }

    pub fn is_admin(&self) -> bool {
        matches!(self, StaffRole::Admin)
    }

    pub fn can_access_accounting(&self) -> bool {
        matches!(self, StaffRole::Admin | StaffRole::Accountant)
    }
}

impl std::fmt::Display for StaffRole {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StaffRole::Admin => write!(f, "Admin"),
            StaffRole::Pos => write!(f, "POS"),
            StaffRole::Accountant => write!(f, "Accountant"),
        }
    }
}

impl FromStr for StaffRole {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "admin" => Ok(StaffRole::Admin),
            "pos" => Ok(StaffRole::Pos),
            "accountant" => Ok(StaffRole::Accountant),
            _ => Err(()),
        }
    }
}

#[derive(Clone, Serialize, Deserialize, ToSchema)]
pub struct Staff {
    pub id: Uuid,
    pub first_name: String,
    pub last_name: String,
    pub mobile_number: String,
    pub photo_link: String,
    pub staff_id: String,
    pub username: String,
    pub password_hash: String,
    pub role: StaffRole,
    pub location_id: Option<Uuid>,
    pub location_name: Option<String>,
}

impl std::fmt::Display for Staff {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}", self.first_name, self.last_name)
    }
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct StaffInput {
    pub id: Option<Uuid>,
    pub first_name: String,
    pub last_name: String,
    pub mobile_number: String,
    pub photo_link: String,
    pub staff_id: String,
    pub username: String,
    pub password: Option<String>,
    #[serde(default)]
    pub role: Option<StaffRole>,
    #[serde(default)]
    pub location_id: Option<Uuid>,
}

#[derive(Serialize, Deserialize, ToSchema, Clone, Default)]
pub struct SalesStats {
    pub total_sales_cents: i64,
    pub count: i64,
}

#[derive(Serialize, Deserialize, ToSchema, Clone, Debug)]
pub struct DailySales {
    pub date: String, // YYYY-MM-DD
    pub total_sales_cents: i64,
    pub count: i64,
}

#[derive(Serialize, Deserialize, ToSchema, Clone, Debug)]
pub struct LocationSalesSummary {
    pub location_id: Uuid,
    pub location_name: String,
    pub total_sales_cents: i64,
    pub count: i64,
}

#[derive(Serialize, Deserialize, ToSchema, Clone, Debug)]
pub struct SalesItemsListResponse {
    pub sales: Vec<SaleItem>,
    pub total_sales_period_cents: i64,
}

#[derive(Serialize, Deserialize, ToSchema, Clone, Debug)]
pub struct TopProduct {
    pub product_name: String,
    pub total_sales_cents: i64,
}

#[derive(Serialize, Deserialize, ToSchema, Clone, Debug)]
pub struct ProductSalesSummary {
    pub product_name: String,
    pub total_quantity: i64,
    pub total_amount_cents: i64,
}

#[derive(Serialize, Deserialize, ToSchema, Clone, Debug)]
pub struct StaffSalesSummary {
    pub staff_id: Uuid,
    pub staff_name: String,
    pub total_sales_cents: i64,
    pub transaction_count: i64,
}


#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, Debug)]
#[serde(rename_all = "snake_case")]
pub enum LocationType {
    Shop,
    Warehouse,
}

impl LocationType {
    pub fn as_str(&self) -> &'static str {
        match self {
            LocationType::Shop => "shop",
            LocationType::Warehouse => "warehouse",
        }
    }
}

impl std::fmt::Display for LocationType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LocationType::Shop => write!(f, "Shop"),
            LocationType::Warehouse => write!(f, "Warehouse"),
        }
    }
}

impl FromStr for LocationType {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "shop" => Ok(LocationType::Shop),
            "warehouse" => Ok(LocationType::Warehouse),
            _ => Err(()),
        }
    }
}

#[derive(Clone, Serialize, Deserialize, ToSchema)]
pub struct Location {
    pub id: Uuid,
    pub name: String,
    pub code: String,
    pub location_type: LocationType,
    pub address: String,
    pub is_active: bool,
}

impl std::fmt::Display for Location {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name)
    }
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct LocationInput {
    pub name: String,
    pub code: String,
    pub location_type: LocationType,
    #[serde(default)]
    pub address: String,
    #[serde(default = "default_active")]
    pub is_active: bool,
}

fn default_active() -> bool {
    true
}

#[derive(Clone, Serialize, Deserialize, ToSchema, Debug)]
pub struct StockLevel {
    pub location_id: Uuid,
    pub location_name: String,
    pub product_id: Uuid,
    pub product_name: String,
    pub product_type: ProductType,
    pub quantity: i64,
    pub total_stock: i64,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct StockItemInput {
    pub product_id: Uuid,
    pub quantity: i64,
    /// Cost per unit for stock increases; falls back to the product cost when absent.
    #[serde(default)]
    pub unit_cost_cents: Option<i64>,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, Debug)]
#[serde(rename_all = "snake_case")]
pub enum StockAdjustmentDirection {
    Increase,
    Decrease,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct StockAdjustmentInput {
    pub location_id: Uuid,
    pub reason: String,
    pub direction: StockAdjustmentDirection,
    pub items: Vec<StockItemInput>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct StockTransferInput {
    pub from_location_id: Uuid,
    pub to_location_id: Uuid,
    pub reason: String,
    pub items: Vec<StockItemInput>,
}

#[derive(Clone, Serialize, Deserialize, ToSchema, Debug)]
pub struct StockMovementItem {
    pub product_id: Option<Uuid>,
    pub product_name: String,
    pub quantity: i64,
}

#[derive(Clone, Serialize, Deserialize, ToSchema, Debug)]
pub struct StockMovement {
    pub id: Uuid,
    pub movement_type: String,
    pub reason: String,
    pub performed_by: Option<Uuid>,
    pub performed_by_name: String,
    pub from_location_id: Option<Uuid>,
    pub from_location_name: Option<String>,
    pub to_location_id: Option<Uuid>,
    pub to_location_name: Option<String>,
    pub sale_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub items: Vec<StockMovementItem>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct StockMovementParams {
    pub location_id: Option<Uuid>,
    pub product_id: Option<Uuid>,
    pub movement_type: Option<String>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub page: Option<i64>,
    pub limit: Option<i64>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct VoidTransactionInput {
    pub reason: String,
}

#[derive(Clone, Serialize, Deserialize, ToSchema, Debug)]
pub struct BusinessSettings {
    pub business_name: String,
    pub receipt_farewell_message: String,
    #[serde(default)]
    pub tin: String,
    #[serde(default)]
    pub vat_number: String,
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub phone: String,
    #[serde(default)]
    pub email: String,
    #[serde(default = "default_timezone")]
    pub timezone: String,
    #[serde(default)]
    pub tax_enabled: bool,
    #[serde(default)]
    pub tax_enabled_from: Option<NaiveDate>,
}

fn default_timezone() -> String {
    "Africa/Accra".to_string()
}

impl Default for BusinessSettings {
    fn default() -> Self {
        Self {
            business_name: "Myvlon Supermarket Chain".to_string(),
            receipt_farewell_message: "Thanks for your Business!".to_string(),
            tin: String::new(),
            vat_number: String::new(),
            address: String::new(),
            phone: String::new(),
            email: String::new(),
            timezone: default_timezone(),
            tax_enabled: false,
            tax_enabled_from: None,
        }
    }
}

// ---------------------------------------------------------------------------
// Accounting
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AccountType {
    Asset,
    Liability,
    Equity,
    Revenue,
    Expense,
}

impl AccountType {
    pub fn as_str(&self) -> &'static str {
        match self {
            AccountType::Asset => "asset",
            AccountType::Liability => "liability",
            AccountType::Equity => "equity",
            AccountType::Revenue => "revenue",
            AccountType::Expense => "expense",
        }
    }
}

impl FromStr for AccountType {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "asset" => Ok(AccountType::Asset),
            "liability" => Ok(AccountType::Liability),
            "equity" => Ok(AccountType::Equity),
            "revenue" => Ok(AccountType::Revenue),
            "expense" => Ok(AccountType::Expense),
            _ => Err(()),
        }
    }
}

impl std::fmt::Display for AccountType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct Account {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub account_type: AccountType,
    pub normal_side: String,
    pub parent_id: Option<Uuid>,
    pub is_postable: bool,
    pub currency: String,
    pub is_active: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum FiscalPeriodStatus {
    Open,
    Closed,
}

impl FiscalPeriodStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            FiscalPeriodStatus::Open => "open",
            FiscalPeriodStatus::Closed => "closed",
        }
    }
}

impl FromStr for FiscalPeriodStatus {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "open" => Ok(FiscalPeriodStatus::Open),
            "closed" => Ok(FiscalPeriodStatus::Closed),
            _ => Err(()),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct FiscalPeriod {
    pub id: Uuid,
    pub name: String,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub status: FiscalPeriodStatus,
    pub closed_at: Option<DateTime<Utc>>,
    pub closed_by: Option<Uuid>,
    pub entry_count: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct JournalLine {
    pub id: Uuid,
    pub account_id: Uuid,
    pub account_code: String,
    pub account_name: String,
    pub debit_cents: i64,
    pub credit_cents: i64,
    pub memo: Option<String>,
    pub location_id: Option<Uuid>,
    pub customer_id: Option<Uuid>,
    pub product_id: Option<Uuid>,
    pub staff_id: Option<Uuid>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct JournalEntry {
    pub id: Uuid,
    pub entry_no: i64,
    pub entry_date: NaiveDate,
    pub period_id: Uuid,
    pub period_name: String,
    pub source_type: String,
    pub source_id: Option<Uuid>,
    pub kind: String,
    pub reversal_of_id: Option<Uuid>,
    pub memo: String,
    pub posted_by: Option<Uuid>,
    pub posted_by_name: Option<String>,
    pub created_at: DateTime<Utc>,
    pub lines: Vec<JournalLine>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct TrialBalanceRow {
    pub account_id: Uuid,
    pub code: String,
    pub name: String,
    pub account_type: AccountType,
    pub debit_cents: i64,
    pub credit_cents: i64,
    pub balance_cents: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct TrialBalance {
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub rows: Vec<TrialBalanceRow>,
    pub total_debit_cents: i64,
    pub total_credit_cents: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct StatementLine {
    pub account_id: Uuid,
    pub code: String,
    pub name: String,
    pub amount_cents: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct ProfitAndLoss {
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub revenue: Vec<StatementLine>,
    pub total_revenue_cents: i64,
    pub cost_of_sales: Vec<StatementLine>,
    pub total_cost_of_sales_cents: i64,
    pub gross_profit_cents: i64,
    pub expenses: Vec<StatementLine>,
    pub total_expenses_cents: i64,
    pub net_profit_cents: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct BalanceSheet {
    pub as_of: NaiveDate,
    pub assets: Vec<StatementLine>,
    pub total_assets_cents: i64,
    pub liabilities: Vec<StatementLine>,
    pub total_liabilities_cents: i64,
    pub equity: Vec<StatementLine>,
    pub total_equity_cents: i64,
    pub current_year_earnings_cents: i64,
    pub total_liabilities_and_equity_cents: i64,
    pub balanced: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct AccountingSummary {
    pub posting_enabled: bool,
    pub go_live_date: Option<NaiveDate>,
    pub tax_enabled: bool,
    pub unposted_sales: i64,
    pub open_period: Option<String>,
    pub current_period_entries: i64,
    pub ar_outstanding_cents: i64,
    pub cash_and_bank_cents: i64,
    pub inventory_value_cents: i64,
    pub revenue_this_period_cents: i64,
    pub expenses_this_period_cents: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct AccountingSettingsInput {
    pub posting_enabled: bool,
    #[serde(default)]
    pub go_live_date: Option<NaiveDate>,
    /// Omitted leaves the stored fiscal year start untouched.
    #[serde(default)]
    pub fiscal_year_start_month: Option<i32>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct PaymentMethod {
    pub code: String,
    pub name: String,
    pub account_id: Uuid,
    pub account_code: String,
    pub is_cash: bool,
    pub is_active: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct PaymentInput {
    pub method: String,
    #[schema(example = 5000)]
    pub amount_cents: i64,
    #[serde(default)]
    pub reference: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct Payment {
    pub id: Uuid,
    pub sale_id: Uuid,
    pub method: String,
    pub method_name: String,
    pub amount_cents: i64,
    pub reference: Option<String>,
    pub received_by: Option<Uuid>,
    pub received_by_name: Option<String>,
    pub reverses_payment_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct TaxComponent {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub rate_bps: i64,
    pub basis: String,
    pub account_id: Uuid,
    pub account_code: String,
    pub effective_from: NaiveDate,
    pub effective_to: Option<NaiveDate>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct TaxCode {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub is_active: bool,
    pub components: Vec<TaxComponent>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SaleStatus {
    Posted,
    Voided,
}

impl Default for SaleStatus {
    fn default() -> Self {
        SaleStatus::Posted
    }
}

impl SaleStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            SaleStatus::Posted => "posted",
            SaleStatus::Voided => "voided",
        }
    }
}

impl FromStr for SaleStatus {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "posted" => Ok(SaleStatus::Posted),
            "voided" => Ok(SaleStatus::Voided),
            _ => Err(()),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct ManualJournalLineInput {
    pub account_code: String,
    #[serde(default)]
    pub debit_cents: i64,
    #[serde(default)]
    pub credit_cents: i64,
    #[serde(default)]
    pub memo: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct ManualJournalInput {
    pub entry_date: NaiveDate,
    pub memo: String,
    pub lines: Vec<ManualJournalLineInput>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct OpeningBalanceLineInput {
    pub account_code: String,
    #[serde(default)]
    pub debit_cents: i64,
    #[serde(default)]
    pub credit_cents: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct OpeningBalanceInput {
    #[serde(default)]
    pub entry_date: Option<NaiveDate>,
    pub lines: Vec<OpeningBalanceLineInput>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct PostPendingResult {
    pub posted: i64,
    pub failed: i64,
    pub errors: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct PeriodCloseChecklist {
    pub period: String,
    pub unposted_sales: i64,
    pub unbalanced_entries: i64,
    pub draft_entries: i64,
    pub can_close: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct ReconciliationRow {
    pub account_code: String,
    pub account_name: String,
    pub ledger_balance_cents: i64,
    pub source_balance_cents: i64,
    pub difference_cents: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct ReconciliationReport {
    pub as_of: NaiveDate,
    pub rows: Vec<ReconciliationRow>,
    pub all_reconciled: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_sale_json() -> serde_json::Value {
        serde_json::json!({
            "date_and_time": "2026-01-01T10:00:00Z",
            "sale_items": [],
            "sales_channel": "mobile",
            "staff_responsible": "00000000-0000-0000-0000-000000000001",
            "receipt_number": "REC-1"
        })
    }

    #[test]
    fn sale_input_location_is_optional_and_round_trips() {
        let input: SaleInput = serde_json::from_value(base_sale_json()).unwrap();
        assert_eq!(input.location_id, None);

        let mut with_location = base_sale_json();
        with_location["location_id"] =
            serde_json::json!("00000000-0000-0000-0000-000000000002");
        let input: SaleInput = serde_json::from_value(with_location).unwrap();
        assert_eq!(
            input.location_id,
            Some(
                Uuid::parse_str("00000000-0000-0000-0000-000000000002")
                    .unwrap()
            )
        );
    }
}
