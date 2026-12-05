//! PDF exports for printable reports.
//!
//! The browser posts nothing: it simply downloads the bytes produced here, so the
//! report always reflects the same filters the sales-history list would return.

use axum::{
    Extension,
    extract::{Query, State},
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use chrono::Utc;
use printpdf::{
    BuiltinFont, Color, Image, ImageTransform, IndirectFontRef, Line, Mm, PdfDocument,
    PdfDocumentReference, PdfLayerIndex, PdfLayerReference, PdfPageIndex, Point, Polygon, Rgb,
    image_crate,
    path::{PaintMode, WindingOrder},
};
use serde::Deserialize;
use shared::models::{BusinessSettings, Sale, SaleStatus};
use sqlx::Row;
use uuid::Uuid;

use crate::AppState;
use crate::auth::Claims;
use crate::handlers::{
    ApiFailure, SalesSearchParams, load_business_settings, query_sales_transactions,
};

const PAGE_W: f32 = 210.0;
const PAGE_H: f32 = 297.0;
const MARGIN: f32 = 14.0;
const CONTENT_W: f32 = PAGE_W - 2.0 * MARGIN;
const HEADER_H: f32 = 34.0;
const CONTENT_BOTTOM: f32 = 26.0;
const ROW_H: f32 = 6.4;
const REPORT_ROW_CAP: i64 = 2000;
const PRODUCT_ROW_LIMIT: usize = 25;
const LOGO: &[u8] = include_bytes!("../../frontend/assets/fs_logo.png");

#[derive(Debug, Deserialize)]
pub struct ReportParams {
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub location_id: Option<Uuid>,
    pub query: Option<String>,
}

// ---------------------------------------------------------------- styling

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::Rgb(Rgb::new(
        r as f32 / 255.0,
        g as f32 / 255.0,
        b as f32 / 255.0,
        None,
    ))
}

fn brand_dark() -> Color {
    rgb(5, 40, 80)
}
fn brand_primary() -> Color {
    rgb(105, 190, 235)
}
fn ink() -> Color {
    rgb(15, 23, 42)
}
fn muted() -> Color {
    rgb(100, 116, 139)
}
fn light() -> Color {
    rgb(203, 220, 235)
}
fn white() -> Color {
    rgb(255, 255, 255)
}
fn surface() -> Color {
    rgb(246, 249, 252)
}
fn zebra() -> Color {
    rgb(250, 252, 254)
}
fn border() -> Color {
    rgb(228, 234, 241)
}
fn amber() -> Color {
    rgb(180, 83, 9)
}
fn void_grey() -> Color {
    rgb(148, 163, 184)
}

/// Helvetica advance widths in 1/1000 em for ASCII 32..=126.
const HELVETICA_WIDTHS: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667,
    611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500,
    222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

fn measure(text: &str, size: f32) -> f32 {
    let millis: u32 = text
        .chars()
        .map(|ch| {
            let code = ch as u32;
            if (32..=126).contains(&code) {
                HELVETICA_WIDTHS[(code - 32) as usize] as u32
            } else {
                556
            }
        })
        .sum();
    millis as f32 / 1000.0 * size * 0.352_777_8
}

fn fit(text: &str, size: f32, max_width: f32) -> String {
    if measure(text, size) <= max_width {
        return text.to_string();
    }
    let mut out = String::new();
    for ch in text.chars() {
        let mut candidate = out.clone();
        candidate.push(ch);
        if measure(&format!("{}...", candidate), size) > max_width {
            break;
        }
        out = candidate;
    }
    format!("{}...", out.trim_end())
}

/// Built-in PDF fonts are WinAnsi encoded; fold typographic characters down to ASCII
/// so business names and customer names keep their meaning instead of vanishing.
fn clean(text: &str) -> String {
    text.chars()
        .map(|ch| match ch {
            '\u{2018}' | '\u{2019}' => '\'',
            '\u{201C}' | '\u{201D}' => '"',
            '\u{2013}' | '\u{2014}' | '\u{2022}' => '-',
            '\u{00A0}' => ' ',
            '\n' | '\r' | '\t' => ' ',
            ch if (ch as u32) < 256 => ch,
            _ => '?',
        })
        .collect()
}

fn fmt_money(cents: i64) -> String {
    let negative = cents < 0;
    let abs = cents.unsigned_abs();
    let units = grouped(abs / 100);
    format!(
        "{}{}.{:02}",
        if negative { "-" } else { "" },
        units,
        abs % 100
    )
}

fn grouped(mut value: u64) -> String {
    if value == 0 {
        return "0".to_string();
    }
    let mut chunks = Vec::new();
    while value > 0 {
        chunks.push(value % 1000);
        value /= 1000;
    }
    let mut out = String::new();
    for (index, chunk) in chunks.iter().rev().enumerate() {
        if index == 0 {
            out.push_str(&chunk.to_string());
        } else {
            out.push_str(&format!(",{:03}", chunk));
        }
    }
    out
}

// ---------------------------------------------------------------- primitives

fn fill_rect(layer: &PdfLayerReference, x: f32, y: f32, w: f32, h: f32, color: Color) {
    layer.set_fill_color(color);
    layer.add_polygon(Polygon {
        rings: vec![vec![
            (Point::new(Mm(x), Mm(y)), false),
            (Point::new(Mm(x + w), Mm(y)), false),
            (Point::new(Mm(x + w), Mm(y + h)), false),
            (Point::new(Mm(x), Mm(y + h)), false),
        ]],
        mode: PaintMode::Fill,
        winding_order: WindingOrder::NonZero,
    });
}

fn hline(layer: &PdfLayerReference, x1: f32, x2: f32, y: f32, color: Color, thickness: f32) {
    layer.set_outline_color(color);
    layer.set_outline_thickness(thickness);
    layer.add_line(Line {
        points: vec![
            (Point::new(Mm(x1), Mm(y)), false),
            (Point::new(Mm(x2), Mm(y)), false),
        ],
        is_closed: false,
    });
}

struct Pdf {
    doc: PdfDocumentReference,
    pages: Vec<(PdfPageIndex, PdfLayerIndex)>,
    layer: PdfLayerReference,
    regular: IndirectFontRef,
    bold: IndirectFontRef,
    y: f32,
    business: BusinessSettings,
}

impl Pdf {
    fn new(business: &BusinessSettings) -> Result<Self, ApiFailure> {
        let (doc, page, layer_index) =
            PdfDocument::new("Sales Report", Mm(PAGE_W), Mm(PAGE_H), "Layer 1");
        let layer = doc.get_page(page).get_layer(layer_index);
        let regular = doc.add_builtin_font(BuiltinFont::Helvetica).map_err(|_| {
            ApiFailure::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not build the report.",
            )
        })?;
        let bold = doc
            .add_builtin_font(BuiltinFont::HelveticaBold)
            .map_err(|_| {
                ApiFailure::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Could not build the report.",
                )
            })?;
        Ok(Self {
            doc,
            pages: vec![(page, layer_index)],
            layer,
            regular,
            bold,
            y: PAGE_H,
            business: business.clone(),
        })
    }

    fn text(&self, value: &str, size: f32, x: f32, y_top: f32, bold: bool, color: Color) {
        let font = if bold { &self.bold } else { &self.regular };
        self.layer.set_fill_color(color);
        self.layer
            .use_text(clean(value), size, Mm(x), Mm(y_top - size * 0.26), font);
    }

    fn text_right(&self, value: &str, size: f32, right: f32, y_top: f32, bold: bool, color: Color) {
        self.text(
            value,
            size,
            right - measure(value, size),
            y_top,
            bold,
            color,
        );
    }

    fn rect(&self, x: f32, y: f32, w: f32, h: f32, color: Color) {
        fill_rect(&self.layer, x, y, w, h, color);
    }

    fn rule(&self, x1: f32, x2: f32, y: f32, color: Color, thickness: f32) {
        hline(&self.layer, x1, x2, y, color, thickness);
    }

    fn page_number(&self) -> usize {
        self.pages.len()
    }

    fn new_page(&mut self) {
        let (page, layer_index) = self.doc.add_page(Mm(PAGE_W), Mm(PAGE_H), "Layer 1");
        self.pages.push((page, layer_index));
        self.layer = self.doc.get_page(page).get_layer(layer_index);
        self.rect(0.0, PAGE_H - 12.0, PAGE_W, 12.0, brand_dark());
        let name = fit(&self.business.business_name, 9.5, CONTENT_W - 60.0);
        self.text(&name, 9.5, MARGIN, PAGE_H - 3.4, true, white());
        self.text_right(
            "Sales Report - continued",
            8.5,
            PAGE_W - MARGIN,
            PAGE_H - 3.6,
            false,
            light(),
        );
        self.y = PAGE_H - 20.0;
    }

    fn ensure(&mut self, needed: f32) {
        if self.y - needed < CONTENT_BOTTOM {
            self.new_page();
        }
    }

    fn section_title(&mut self, title: &str, hint: Option<&str>) {
        self.ensure(18.0);
        self.text(title, 11.5, MARGIN, self.y, true, ink());
        if let Some(hint) = hint {
            self.text_right(hint, 8.0, PAGE_W - MARGIN, self.y + 1.2, false, muted());
        }
        self.y -= 4.5;
        self.rule(MARGIN, PAGE_W - MARGIN, self.y, border(), 0.8);
        self.y -= 5.0;
    }
}

// ---------------------------------------------------------------- report data

struct ProductRow {
    name: String,
    quantity: i64,
    revenue: i64,
}

struct ReportRow {
    date: String,
    receipt: String,
    customer: String,
    cashier: String,
    channel: String,
    total: i64,
    voided: bool,
}

struct ReportData {
    business: BusinessSettings,
    currency: String,
    period: String,
    stores: String,
    generated_at: String,
    prepared_by: String,
    filter_note: Option<String>,
    count: usize,
    voided: usize,
    gross: i64,
    discounts: i64,
    tax: i64,
    net: i64,
    average: i64,
    products: Vec<ProductRow>,
    rows: Vec<ReportRow>,
    truncated: bool,
}

impl ReportData {
    fn money(&self, cents: i64) -> String {
        format!("{} {}", self.currency, fmt_money(cents))
    }
}

// ---------------------------------------------------------------- rendering

#[utoipa::path(
    get,
    path = "/api/reports/sales.pdf",
    tag = "Reports",
    params(
        ("start_date" = Option<String>, Query, description = "Inclusive start date (YYYY-MM-DD)"),
        ("end_date" = Option<String>, Query, description = "Inclusive end date (YYYY-MM-DD)"),
        ("location_id" = Option<Uuid>, Query, description = "Restrict the report to a single store")
    ),
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "PDF sales report for the selected period", content_type = "application/pdf"),
        (status = 400, description = "The start date is after the end date")
    )
)]
pub async fn sales_report_pdf(
    State(state): State<AppState>,
    Extension(claims): Extension<Claims>,
    Query(params): Query<ReportParams>,
) -> Result<Response, ApiFailure> {
    let start = params
        .start_date
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let end = params
        .end_date
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);

    if let (Some(start), Some(end)) = (&start, &end) {
        if start > end {
            return Err(ApiFailure::new(
                StatusCode::BAD_REQUEST,
                "The start date must be on or before the end date.",
            ));
        }
    }

    let search = SalesSearchParams {
        start_date: start.clone(),
        end_date: end.clone(),
        page: Some(1),
        limit: Some(REPORT_ROW_CAP),
        query: params
            .query
            .clone()
            .filter(|value| !value.trim().is_empty()),
        location_id: params.location_id,
    };

    let sales = query_sales_transactions(&state.db, &claims, &search)
        .await
        .map_err(ApiFailure::from)?;

    let business = load_business_settings(&state.db)
        .await
        .map_err(ApiFailure::from)?;

    let prepared_by = staff_label(&state.db, &claims).await;

    let posted: Vec<&Sale> = sales
        .iter()
        .filter(|sale| matches!(sale.status, SaleStatus::Posted))
        .collect();
    let voided = sales.len() - posted.len();

    let gross: i64 = posted.iter().map(|sale| sale.total_cents).sum();
    let discounts: i64 = posted.iter().map(|sale| sale.discount).sum();
    let net: i64 = posted.iter().map(|sale| sale.total_resolved).sum();
    let average = if posted.is_empty() {
        0
    } else {
        net / posted.len() as i64
    };

    let posted_ids: Vec<Uuid> = posted.iter().map(|sale| sale.id).collect();
    let tax = sum_tax(&state.db, &posted_ids).await?;
    let products = top_products(&state.db, &posted_ids).await?;

    let mut stores: Vec<String> = sales
        .iter()
        .filter_map(|sale| sale.location_name.clone())
        .filter(|name| !name.trim().is_empty())
        .collect();
    stores.sort();
    stores.dedup();

    let currency = std::env::var("CURRENCY_SYMBOL")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "GHS".to_string());

    let period = match (&start, &end) {
        (Some(start), Some(end)) => format!("{} to {}", start, end),
        (Some(start), None) => format!("From {}", start),
        (None, Some(end)) => format!("Up to {}", end),
        (None, None) => "All recorded transactions".to_string(),
    };

    let rows = sales
        .iter()
        .map(|sale| ReportRow {
            date: sale.date_and_time.format("%Y-%m-%d %H:%M").to_string(),
            receipt: sale.receipt_number.clone(),
            customer: sale
                .customer_name
                .clone()
                .unwrap_or_else(|| "Walk-in".to_string()),
            cashier: sale.staff_name.clone().unwrap_or_else(|| "-".to_string()),
            channel: sale.sales_channel.to_string(),
            total: sale.total_cents,
            voided: matches!(sale.status, SaleStatus::Voided),
        })
        .collect();

    let data = ReportData {
        business,
        currency,
        period,
        stores: if stores.is_empty() {
            "All stores".to_string()
        } else {
            stores.join(", ")
        },
        generated_at: Utc::now().format("%Y-%m-%d %H:%M UTC").to_string(),
        prepared_by,
        filter_note: search.query.clone(),
        count: posted.len(),
        voided,
        gross,
        discounts,
        tax,
        net,
        average,
        products,
        rows,
        truncated: sales.len() as i64 >= REPORT_ROW_CAP,
    };

    let bytes = render(&data)?;

    let file_name = format!(
        "fastsales-sales-report-{}-to-{}.pdf",
        start.unwrap_or_else(|| "all".to_string()),
        end.unwrap_or_else(|| "all".to_string())
    );
    let mut response = (StatusCode::OK, bytes).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/pdf"),
    );
    response.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&format!("attachment; filename=\"{}\"", file_name))
            .map_err(|_| ApiFailure::from(StatusCode::INTERNAL_SERVER_ERROR))?,
    );
    Ok(response)
}

async fn staff_label(db: &sqlx::PgPool, claims: &Claims) -> String {
    let id = Uuid::parse_str(&claims.sub).ok();
    if let Some(id) = id {
        if let Ok(row) = sqlx::query(
            "SELECT NULLIF(TRIM(COALESCE(first_name, '') || ' ' || COALESCE(last_name, '')), '') AS name, role \
               FROM staff WHERE id = $1",
        )
        .bind(id)
        .fetch_one(db)
        .await
        {
            let name: Option<String> = row.get("name");
            let role: String = row.get("role");
            if let Some(name) = name {
                return format!("{} ({})", name, role);
            }
        }
    }
    claims.role.clone()
}

async fn sum_tax(db: &sqlx::PgPool, sale_ids: &[Uuid]) -> Result<i64, ApiFailure> {
    if sale_ids.is_empty() {
        return Ok(0);
    }
    let row = sqlx::query(
        "SELECT COALESCE(SUM(t.amount_cents), 0)::BIGINT AS total \
           FROM sale_item_taxes t \
           JOIN sale_items i ON i.id = t.sale_item_id \
          WHERE i.sale_id = ANY($1) AND i.voided_at IS NULL",
    )
    .bind(sale_ids)
    .fetch_one(db)
    .await
    .map_err(|_| ApiFailure::from(StatusCode::INTERNAL_SERVER_ERROR))?;
    Ok(row.get("total"))
}

async fn top_products(db: &sqlx::PgPool, sale_ids: &[Uuid]) -> Result<Vec<ProductRow>, ApiFailure> {
    if sale_ids.is_empty() {
        return Ok(Vec::new());
    }
    let rows = sqlx::query(
        "SELECT COALESCE(NULLIF(TRIM(i.product_name), ''), p.name, 'Unknown item') AS name, \
                COALESCE(SUM(i.quantity), 0)::BIGINT AS quantity, \
                COALESCE(SUM(i.total_cents), 0)::BIGINT AS revenue \
           FROM sale_items i \
           LEFT JOIN products p ON p.id = i.product_id \
          WHERE i.sale_id = ANY($1) AND i.voided_at IS NULL \
          GROUP BY 1 \
          ORDER BY revenue DESC, name ASC \
          LIMIT $2",
    )
    .bind(sale_ids)
    .bind(PRODUCT_ROW_LIMIT as i64)
    .fetch_all(db)
    .await
    .map_err(|_| ApiFailure::from(StatusCode::INTERNAL_SERVER_ERROR))?;
    Ok(rows
        .into_iter()
        .map(|row| ProductRow {
            name: row.get("name"),
            quantity: row.get("quantity"),
            revenue: row.get("revenue"),
        })
        .collect())
}

fn render(data: &ReportData) -> Result<Vec<u8>, ApiFailure> {
    let mut pdf = Pdf::new(&data.business)?;

    draw_cover(&mut pdf, data)?;
    draw_summary(&mut pdf, data);
    draw_products(&mut pdf, data);
    draw_transactions(&mut pdf, data);
    draw_footers(&pdf, data);

    pdf.doc.save_to_bytes().map_err(|_| {
        ApiFailure::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not build the report.",
        )
    })
}

fn draw_cover(pdf: &mut Pdf, data: &ReportData) -> Result<(), ApiFailure> {
    pdf.rect(0.0, PAGE_H - HEADER_H, PAGE_W, HEADER_H, brand_dark());
    pdf.rect(0.0, PAGE_H - HEADER_H - 1.6, PAGE_W, 1.6, brand_primary());

    let logo = image_crate::load_from_memory(LOGO)
        .map_err(|_| {
            ApiFailure::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Could not build the report.",
            )
        })?
        .into_rgb8();
    let logo_size = 22.0;
    let dpi = logo.width() as f32 / (logo_size / 25.4);
    Image::from_dynamic_image(&image_crate::DynamicImage::ImageRgb8(logo)).add_to_layer(
        pdf.layer.clone(),
        ImageTransform {
            translate_x: Some(Mm(MARGIN)),
            translate_y: Some(Mm(PAGE_H - logo_size - 6.0)),
            dpi: Some(dpi),
            ..Default::default()
        },
    );

    let text_left = MARGIN + logo_size + 5.0;
    let business_name = fit(&data.business.business_name, 15.0, 82.0);
    pdf.text(
        &business_name,
        15.0,
        text_left,
        PAGE_H - 10.5,
        true,
        white(),
    );

    let mut details: Vec<String> = Vec::new();
    if !data.business.address.trim().is_empty() {
        details.push(data.business.address.trim().to_string());
    }
    let mut contact: Vec<String> = Vec::new();
    if !data.business.phone.trim().is_empty() {
        contact.push(format!("Tel: {}", data.business.phone.trim()));
    }
    if !data.business.tin.trim().is_empty() {
        contact.push(format!("TIN: {}", data.business.tin.trim()));
    }
    if !data.business.vat_number.trim().is_empty() {
        contact.push(format!("VAT: {}", data.business.vat_number.trim()));
    }
    if !contact.is_empty() {
        details.push(contact.join("   "));
    }

    let mut line_y = PAGE_H - 16.5;
    for line in details.iter().take(2) {
        pdf.text(
            &fit(line, 8.0, 84.0),
            8.0,
            text_left,
            line_y,
            false,
            light(),
        );
        line_y -= 4.4;
    }

    pdf.text_right(
        "SALES REPORT",
        14.0,
        PAGE_W - MARGIN,
        PAGE_H - 10.5,
        true,
        white(),
    );
    pdf.text_right(
        &fit(&data.period, 9.0, 78.0),
        9.0,
        PAGE_W - MARGIN,
        PAGE_H - 18.0,
        false,
        brand_primary(),
    );
    pdf.text_right(
        &format!("Generated {}", data.generated_at),
        7.8,
        PAGE_W - MARGIN,
        PAGE_H - 23.5,
        false,
        light(),
    );

    // Meta strip
    let box_top = PAGE_H - HEADER_H - 8.0;
    let box_h = 18.0;
    pdf.rect(MARGIN, box_top - box_h, CONTENT_W, box_h, surface());
    pdf.rule(MARGIN, PAGE_W - MARGIN, box_top - box_h, border(), 0.7);
    pdf.rule(MARGIN, PAGE_W - MARGIN, box_top, border(), 0.7);

    let left_x = MARGIN + 4.0;
    let right_x = MARGIN + CONTENT_W / 2.0 + 2.0;
    let row_one = box_top - 2.6;
    let row_two = box_top - 10.2;

    meta_field(pdf, "PERIOD", &data.period, left_x, row_one, 76.0);
    meta_field(
        pdf,
        "GENERATED BY",
        &data.prepared_by,
        right_x,
        row_one,
        80.0,
    );
    meta_field(pdf, "STORES", &data.stores, left_x, row_two, 76.0);
    match &data.filter_note {
        Some(note) => meta_field(pdf, "SEARCH", note, right_x, row_two, 80.0),
        None => meta_field(
            pdf,
            "TRANSACTIONS",
            &format!("{} posted", data.count),
            right_x,
            row_two,
            80.0,
        ),
    }

    pdf.y = box_top - box_h - 10.0;
    Ok(())
}

fn meta_field(pdf: &Pdf, label: &str, value: &str, x: f32, y_top: f32, max_width: f32) {
    pdf.text(label, 6.4, x, y_top, true, muted());
    let value_x = x + measure(label, 6.4) + 2.4;
    let available = (max_width - (value_x - x)).max(10.0);
    pdf.text(
        &fit(value, 8.6, available),
        8.6,
        value_x,
        y_top - 0.4,
        false,
        ink(),
    );
}

fn draw_summary(pdf: &mut Pdf, data: &ReportData) {
    pdf.section_title(
        "Summary",
        Some(&format!("{} posted transactions", data.count)),
    );

    let cards: [(&str, String); 6] = [
        ("TRANSACTIONS", data.count.to_string()),
        ("GROSS SALES", data.money(data.gross)),
        ("DISCOUNTS", data.money(data.discounts)),
        ("TAX (INCLUDED)", data.money(data.tax)),
        ("NET SALES", data.money(data.net)),
        ("AVERAGE SALE", data.money(data.average)),
    ];

    let gap = 4.0;
    let card_w = (CONTENT_W - 2.0 * gap) / 3.0;
    let card_h = 21.0;
    for (index, (label, value)) in cards.iter().enumerate() {
        let column = index % 3;
        let row = index / 3;
        let x = MARGIN + column as f32 * (card_w + gap);
        let top = pdf.y - row as f32 * (card_h + gap);
        pdf.rect(x, top - card_h, card_w, card_h, surface());
        pdf.rule(x, x + card_w, top - card_h, border(), 0.7);
        pdf.rule(x, x + card_w, top, border(), 0.7);
        pdf.rect(
            x,
            top - card_h,
            1.2,
            card_h,
            if row == 1 {
                brand_primary()
            } else {
                brand_dark()
            },
        );
        pdf.text(label, 6.6, x + 4.0, top - 3.6, true, muted());
        let value_size = 13.0;
        pdf.text(
            &fit(value, value_size, card_w - 8.0),
            value_size,
            x + 4.0,
            top - 10.0,
            true,
            ink(),
        );
    }
    pdf.y -= 2.0 * card_h + gap + 6.0;

    if data.voided > 0 {
        pdf.ensure(8.0);
        let note = if data.voided == 1 {
            "1 voided transaction is listed but excluded from the totals.".to_string()
        } else {
            format!(
                "{} voided transactions are listed but excluded from the totals.",
                data.voided
            )
        };
        pdf.rect(MARGIN, pdf.y - 7.0, CONTENT_W, 7.0, rgb(255, 251, 235));
        pdf.text(&note, 8.2, MARGIN + 3.0, pdf.y - 1.4, false, amber());
        pdf.y -= 11.0;
    }

    if data.truncated {
        pdf.ensure(8.0);
        pdf.text(
            &format!(
                "Only the first {} transactions of this period are included in this report.",
                REPORT_ROW_CAP
            ),
            8.0,
            MARGIN,
            pdf.y,
            false,
            amber(),
        );
        pdf.y -= 7.0;
    }
    pdf.y -= 2.0;
}

fn draw_products(pdf: &mut Pdf, data: &ReportData) {
    pdf.section_title("Top Products", Some("by revenue, voided items excluded"));

    if data.products.is_empty() {
        pdf.text(
            "No product lines recorded for this period.",
            8.6,
            MARGIN,
            pdf.y,
            false,
            muted(),
        );
        pdf.y -= 10.0;
        return;
    }

    let qty_right = 132.0;
    let revenue_right = 168.0;
    let share_right = PAGE_W - MARGIN;

    let header = |pdf: &Pdf| {
        pdf.text("Product", 7.2, MARGIN, pdf.y, true, muted());
        pdf.text_right("Qty", 7.2, qty_right, pdf.y, true, muted());
        pdf.text_right("Revenue", 7.2, revenue_right, pdf.y, true, muted());
        pdf.text_right("Share", 7.2, share_right, pdf.y, true, muted());
    };

    let mut header_page = pdf.page_number();
    header(pdf);
    pdf.y -= 3.6;
    pdf.rule(MARGIN, PAGE_W - MARGIN, pdf.y, border(), 0.8);
    pdf.y -= 1.2;

    let total_revenue: i64 = data.products.iter().map(|row| row.revenue).sum();
    for (index, product) in data.products.iter().enumerate() {
        pdf.ensure(ROW_H);
        if pdf.page_number() != header_page {
            header_page = pdf.page_number();
            header(pdf);
            pdf.y -= 3.6;
            pdf.rule(MARGIN, PAGE_W - MARGIN, pdf.y, border(), 0.8);
            pdf.y -= 1.2;
        }
        if index % 2 == 1 {
            pdf.rect(MARGIN, pdf.y - ROW_H + 1.2, CONTENT_W, ROW_H, zebra());
        }
        let name = fit(&product.name, 8.4, qty_right - MARGIN - 24.0);
        pdf.text(&name, 8.4, MARGIN, pdf.y, false, ink());
        pdf.text_right(
            &product.quantity.to_string(),
            8.4,
            qty_right,
            pdf.y,
            false,
            ink(),
        );
        pdf.text_right(
            &fmt_money(product.revenue),
            8.4,
            revenue_right,
            pdf.y,
            false,
            ink(),
        );
        let share = if total_revenue > 0 {
            product.revenue as f64 / total_revenue as f64 * 100.0
        } else {
            0.0
        };
        pdf.text_right(
            &format!("{:.1}%", share),
            8.4,
            share_right,
            pdf.y,
            false,
            muted(),
        );
        pdf.y -= ROW_H;
    }

    let total_quantity: i64 = data.products.iter().map(|row| row.quantity).sum();
    pdf.ensure(ROW_H + 2.0);
    pdf.rule(MARGIN, PAGE_W - MARGIN, pdf.y + 1.2, border(), 0.5);
    pdf.text(
        "Total (top products)",
        8.2,
        MARGIN,
        pdf.y - 1.0,
        true,
        ink(),
    );
    pdf.text_right(
        &total_quantity.to_string(),
        8.2,
        qty_right,
        pdf.y - 1.0,
        true,
        ink(),
    );
    pdf.text_right(
        &fmt_money(total_revenue),
        8.2,
        revenue_right,
        pdf.y - 1.0,
        true,
        ink(),
    );
    pdf.y -= ROW_H + 8.0;
}

fn draw_transactions(pdf: &mut Pdf, data: &ReportData) {
    pdf.section_title(
        "Transactions",
        Some(&format!(
            "{} {}",
            data.count,
            if data.count == 1 { "sale" } else { "sales" }
        )),
    );

    if data.rows.is_empty() {
        pdf.text(
            "No transactions in the selected period.",
            8.6,
            MARGIN,
            pdf.y,
            false,
            muted(),
        );
        pdf.y -= 10.0;
        return;
    }

    let receipt_x = 40.0;
    let customer_x = 101.0;
    let cashier_x = 131.0;
    let channel_x = 163.0;
    let total_right = PAGE_W - MARGIN;

    let header = |pdf: &Pdf| {
        pdf.text("Date", 7.2, MARGIN, pdf.y, true, muted());
        pdf.text("Receipt #", 7.2, receipt_x, pdf.y, true, muted());
        pdf.text("Customer", 7.2, customer_x, pdf.y, true, muted());
        pdf.text("Cashier", 7.2, cashier_x, pdf.y, true, muted());
        pdf.text("Channel", 7.2, channel_x, pdf.y, true, muted());
        pdf.text_right("Total", 7.2, total_right, pdf.y, true, muted());
    };

    let mut header_page = pdf.page_number();
    header(pdf);
    pdf.y -= 3.6;
    pdf.rule(MARGIN, PAGE_W - MARGIN, pdf.y, border(), 0.8);
    pdf.y -= 1.2;

    for (index, row) in data.rows.iter().enumerate() {
        pdf.ensure(ROW_H);
        if pdf.page_number() != header_page {
            header_page = pdf.page_number();
            header(pdf);
            pdf.y -= 3.6;
            pdf.rule(MARGIN, PAGE_W - MARGIN, pdf.y, border(), 0.8);
            pdf.y -= 1.2;
        }
        if index % 2 == 1 {
            pdf.rect(MARGIN, pdf.y - ROW_H + 1.2, CONTENT_W, ROW_H, zebra());
        }
        let cell_color = if row.voided { void_grey() } else { ink() };
        let date = fit(&row.date, 8.0, receipt_x - MARGIN - 2.0);
        pdf.text(&date, 8.0, MARGIN, pdf.y, false, cell_color.clone());
        let receipt = fit(&row.receipt, 7.0, customer_x - receipt_x - 3.0);
        pdf.text(
            &receipt,
            7.0,
            receipt_x,
            pdf.y,
            row.voided,
            cell_color.clone(),
        );
        if row.voided {
            let badge_x = receipt_x + measure(&receipt, 7.0) + 1.6;
            let badge_w = measure("VOID", 5.8) + 2.6;
            pdf.rect(badge_x, pdf.y - 4.0, badge_w, 3.6, amber());
            pdf.text("VOID", 5.8, badge_x + 1.3, pdf.y - 0.6, true, white());
        }
        let customer = fit(&row.customer, 8.0, cashier_x - customer_x - 2.0);
        pdf.text(&customer, 8.0, customer_x, pdf.y, false, cell_color.clone());
        let cashier = fit(&row.cashier, 8.0, channel_x - cashier_x - 2.0);
        pdf.text(&cashier, 8.0, cashier_x, pdf.y, false, cell_color.clone());
        let channel = fit(&row.channel, 8.0, total_right - channel_x - 20.0);
        pdf.text(&channel, 8.0, channel_x, pdf.y, false, cell_color.clone());
        pdf.text_right(
            &fmt_money(row.total),
            8.2,
            total_right,
            pdf.y,
            false,
            cell_color,
        );
        pdf.y -= ROW_H;
    }

    pdf.ensure(ROW_H + 2.0);
    pdf.rule(MARGIN, PAGE_W - MARGIN, pdf.y + 1.2, border(), 0.5);
    pdf.text(
        "Totals (excluding voided)",
        8.4,
        MARGIN,
        pdf.y - 1.0,
        true,
        ink(),
    );
    pdf.text_right(
        &format!(
            "{}   Gross {}",
            data.money(data.net),
            data.money(data.gross)
        ),
        8.4,
        total_right,
        pdf.y - 1.0,
        true,
        ink(),
    );
    pdf.y -= ROW_H + 4.0;
}

fn draw_footers(pdf: &Pdf, data: &ReportData) {
    let total = pdf.pages.len();
    let farewell = data.business.receipt_farewell_message.trim();
    for (index, (page, layer_index)) in pdf.pages.iter().enumerate() {
        let layer = pdf.doc.get_page(*page).get_layer(*layer_index);
        hline(&layer, MARGIN, PAGE_W - MARGIN, 20.0, border(), 0.7);

        let left = if farewell.is_empty() {
            "Generated by FastSales".to_string()
        } else {
            format!("{}  -  Generated by FastSales", farewell)
        };
        layer.set_fill_color(muted());
        layer.use_text(
            clean(&fit(&left, 7.6, CONTENT_W - 40.0)),
            7.6,
            Mm(MARGIN),
            Mm(15.2),
            &pdf.regular,
        );

        let label = format!("Page {} of {}", index + 1, total);
        let x = PAGE_W - MARGIN - measure(&label, 7.6);
        layer.use_text(label, 7.6, Mm(x), Mm(15.2), &pdf.regular);
    }
}
