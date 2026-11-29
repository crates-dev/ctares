use super::*;

thread_local! {
    pub(crate) static JWT_TLS_SCRATCH: RefCell<JwtTlsScratch> = RefCell::new(JwtTlsScratch::new());
}

pub(crate) static DEFAULT_HS256_VALIDATION: OnceLock<Validation> = OnceLock::new();
