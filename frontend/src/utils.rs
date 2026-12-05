pub const CURRENCY: &str = match option_env!("CURRENCY") {
    Some(c) => c,
    None => "GHS",
};

pub const DEFAULT_BUSINESS_NAME: &str = "Myvlon Supermarket Chain";
pub const DEFAULT_RECEIPT_FAREWELL_MESSAGE: &str = "Thanks for your Business!";

/// Percent-encodes a query-string component.
pub fn url_encode(value: &str) -> String {
    let mut encoded = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(byte as char)
            }
            _ => encoded.push_str(&format!("%{:02X}", byte)),
        }
    }
    encoded
}

/// Fetches the PDF sales report for a period and hands it to the browser as a download.
#[cfg(target_arch = "wasm32")]
pub async fn download_sales_report(start_date: &str, end_date: &str) -> Result<(), String> {
    use gloo_net::http::Request;
    use wasm_bindgen::JsCast;

    let failure = || "The report could not be downloaded.".to_string();
    let window = web_sys::window().ok_or_else(failure)?;
    let token = window
        .local_storage()
        .ok()
        .flatten()
        .and_then(|storage| storage.get_item("jwt_token").ok().flatten())
        .unwrap_or_default();
    if token.is_empty() {
        return Err("SESSION_EXPIRED".to_string());
    }

    let url = format!(
        "/api/reports/sales.pdf?start_date={}&end_date={}",
        url_encode(start_date),
        url_encode(end_date)
    );
    let response = Request::get(&url)
        .header("Authorization", &format!("Bearer {}", token))
        .send()
        .await
        .map_err(|_| "Network error while generating the report.".to_string())?;

    if response.status() == 401 {
        return Err("SESSION_EXPIRED".to_string());
    }
    if !response.ok() {
        let detail = response.text().await.unwrap_or_default();
        let message = serde_json::from_str::<serde_json::Value>(&detail)
            .ok()
            .and_then(|value| {
                value
                    .get("message")
                    .and_then(|message| message.as_str())
                    .map(str::to_string)
            })
            .or_else(|| {
                let trimmed = detail.trim();
                (!trimmed.is_empty()).then(|| trimmed.to_string())
            });
        return Err(message.unwrap_or_else(|| {
            format!(
                "Could not generate the report (HTTP {}).",
                response.status()
            )
        }));
    }

    let bytes = response.binary().await.map_err(|_| failure())?;
    let parts = js_sys::Array::new();
    parts.push(&js_sys::Uint8Array::from(bytes.as_slice()).buffer());
    let mut options = web_sys::BlobPropertyBag::new();
    options.set_type("application/pdf");
    let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &options)
        .map_err(|_| failure())?;
    let object_url = web_sys::Url::create_object_url_with_blob(&blob).map_err(|_| failure())?;

    let document = window.document().ok_or_else(failure)?;
    let anchor = document
        .create_element("a")
        .map_err(|_| failure())?
        .dyn_into::<web_sys::HtmlAnchorElement>()
        .map_err(|_| failure())?;
    anchor.set_href(&object_url);
    anchor.set_download(&format!(
        "fastsales-sales-report-{}-to-{}.pdf",
        start_date, end_date
    ));
    let body = document.body().ok_or_else(failure)?;
    body.append_child(&anchor).map_err(|_| failure())?;
    anchor.click();
    let _ = body.remove_child(&anchor);

    // Safari aborts the download if the object URL is revoked in the same tick.
    let revoke_url = object_url.clone();
    let revoke = wasm_bindgen::closure::Closure::<dyn FnMut()>::once(move || {
        let _ = web_sys::Url::revoke_object_url(&revoke_url);
    });
    let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(
        revoke.as_ref().unchecked_ref(),
        30_000,
    );
    revoke.forget();

    Ok(())
}
