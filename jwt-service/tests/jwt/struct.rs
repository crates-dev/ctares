use super::*;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct TestCustomClaims {
    pub(crate) tenant: String,
    pub(crate) level: u32,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct FailingSerializeClaims;
