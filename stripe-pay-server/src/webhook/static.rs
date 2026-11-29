use super::*;

thread_local! {
    pub(crate) static WEBHOOK_HMAC_CACHE: RefCell<WebhookHmacCache> =
        RefCell::new(WebhookHmacCache::new());
}
