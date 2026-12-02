pub const CURRENCY: &str = match option_env!("CURRENCY") {
    Some(c) => c,
    None => "GHS",
};

pub const DEFAULT_BUSINESS_NAME: &str = "Myvlon Supermarket Chain";
pub const DEFAULT_RECEIPT_FAREWELL_MESSAGE: &str = "Thanks for your Business!";
