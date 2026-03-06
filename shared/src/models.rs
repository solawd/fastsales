use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::str::FromStr;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Clone, Serialize, Deserialize, ToSchema, Debug)]
pub struct Product {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub price_cents: i64,
    pub stock: i64,
    pub product_type: ProductType,
    #[schema(no_recursion)]
    pub details: Vec<ProductDetails>,
}

impl std::fmt::Display for Product {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name)
    }
}

#[derive(Serialize, Deserialize, ToSchema, Clone, Debug)]
pub struct ProductInput {
    pub name: String,
    pub description: String,
    pub price_cents: i64,
    pub stock: i64,
    pub product_type: ProductType,
    #[schema(no_recursion)]
    pub details: Vec<ProductDetailsInput>,
}

#[derive(Clone, Serialize, Deserialize, ToSchema, Debug)]
pub struct ProductDetails {
    pub product_id: Uuid,
    pub detail_name: String,
    pub detail_value: String,
}

#[derive(Clone, Serialize, Deserialize, ToSchema, Debug)]
pub struct ProductDetailsInput {
    pub detail_name: String,
    pub detail_value: String,
}

#[derive(Clone, Serialize, Deserialize, ToSchema, Debug, PartialEq)]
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

#[derive(Clone, Serialize, Deserialize, ToSchema, Debug)]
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

#[derive(Serialize, Deserialize, ToSchema, Clone, Debug)]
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

#[derive(Clone, Serialize, Deserialize, ToSchema, Debug)]
pub struct CustomerDetails {
    pub customer_id: Uuid,
    pub detail_name: String,
    pub detail_value: String,
}

#[derive(Clone, Serialize, Deserialize, ToSchema, Debug)]
pub struct CustomerDetailsInput {
    pub detail_name: String,
    pub detail_value: String,
}

#[derive(Clone, Serialize, Deserialize, ToSchema, Debug)]
pub struct SaleItem {
    pub id: Uuid,
    pub sale_id: Option<Uuid>,
    pub product_id: Uuid,
    pub customer_id: Option<Uuid>,
    pub date_of_sale: DateTime<Utc>,
    pub quantity: i64,
    pub discount: i64,
    pub total_cents: i64,
    pub total_resolved: i64,
    pub note: Option<String>,
    pub product_name: Option<String>,
    pub price_per_item: Option<i64>,
}

#[derive(Serialize, Deserialize, ToSchema, Clone, Debug)]
pub struct SaleItemInput {
    pub sale_id: Option<Uuid>,
    pub product_id: Uuid,
    pub customer_id: Option<Uuid>,
    pub date_of_sale: DateTime<Utc>,
    pub quantity: i64,
    pub discount: i64,
    pub total_cents: i64,
    pub total_resolved: i64,
    pub note: Option<String>,
}

#[derive(Clone, Serialize, Deserialize, ToSchema, Debug)]
pub struct Sale {
    pub id: Uuid,
    pub customer_id: Option<Uuid>,
    pub date_and_time: DateTime<Utc>,
    #[schema(no_recursion)]
    pub sale_items: Vec<SaleItem>,
    pub total_cents: i64,
    pub discount: i64,
    pub total_resolved: i64,
    pub sales_channel: SalesChannel,
    pub staff_responsible: Uuid,
    pub company_branch: String,
    pub car_number: Option<String>,
    pub receipt_number: String,
}

#[derive(Serialize, Deserialize, ToSchema, Clone, Debug)]
pub struct SaleInput {
    pub customer_id: Option<Uuid>,
    pub date_and_time: DateTime<Utc>,
    pub sale_items: Vec<SaleItemInput>,
    pub total_cents: i64,
    pub discount: i64,
    pub total_resolved: i64,
    pub sales_channel: SalesChannel,
    pub staff_responsible: Uuid,
    pub company_branch: String,
    pub car_number: String,
    pub receipt_number: String,
}

#[derive(Clone, Serialize, Deserialize, ToSchema, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum SalesChannel {
    InStore,
    Online,
    Reseller,
    Mobile,
    Web,
}

impl std::fmt::Display for SalesChannel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}",
            match self {
                SalesChannel::InStore => "in_store",
                SalesChannel::Online => "online",
                SalesChannel::Reseller => "reseller",
                SalesChannel::Mobile => "mobile",
                SalesChannel::Web => "web",
            }
        )
    }
}

impl FromStr for SalesChannel {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "in_store" => Ok(SalesChannel::InStore),
            "online" => Ok(SalesChannel::Online),
            "reseller" => Ok(SalesChannel::Reseller),
            "mobile" => Ok(SalesChannel::Mobile),
            "web" => Ok(SalesChannel::Web),
            _ => Err(()),
        }
    }
}

#[derive(Clone, Serialize, Deserialize, ToSchema, Debug)]
pub struct Staff {
    pub id: Uuid,
    pub staff_id: String,
    pub first_name: String,
    pub last_name: String,
    pub mobile_number: String,
    pub photo_link: String,
    pub username: String,
    #[serde(skip_serializing)]
    pub password_hash: String,
}

#[derive(Serialize, Deserialize, ToSchema, Clone, Debug)]
pub struct StaffInput {
    pub id: Option<Uuid>,
    pub staff_id: String,
    pub first_name: String,
    pub last_name: String,
    pub mobile_number: String,
    pub photo_link: String,
    pub username: String,
    pub password: Option<String>,
}

#[derive(Serialize, Deserialize, ToSchema, Clone, Debug)]
pub struct SalesItemsListResponse {
    pub sales: Vec<SaleItem>,
    pub total_sales_period_cents: i64,
}

#[derive(Serialize, Deserialize, ToSchema, Clone, Debug)]
pub struct PaginatedSalesResponse {
    pub sales: Vec<Sale>,
    pub total_count: i64,
    pub total_pages: i64,
}

#[derive(Serialize, Deserialize, ToSchema, Default, Clone, Debug)]
pub struct SalesStats {
    pub total_sales_cents: i64,
    pub count: i64,
}

#[derive(Serialize, Deserialize, ToSchema, Clone, Debug)]
pub struct DailySales {
    pub date: String,
    pub total_sales_cents: i64,
    pub count: i64,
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

#[derive(Serialize, Deserialize, ToSchema, Debug)]
pub struct StaffSalesSummary {
    pub staff_id: Uuid,
    pub staff_name: String,
    pub total_sales_cents: i64,
    pub transaction_count: i64,
}

#[derive(Serialize, Deserialize, ToSchema, Clone, Debug)]
pub struct CurrencyResponse {
    pub currency: String,
}

#[derive(Serialize, Deserialize, ToSchema, Clone, Debug)]
pub struct UploadResponse {
    pub url: String,
}

#[derive(Serialize, Deserialize, ToSchema, Clone, Debug)]
pub struct ShopSettings {
    pub shop_name: String,
    pub receipt_tagline: String,
    pub shop_logo_url: Option<String>,
}
