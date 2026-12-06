use super::*;

impl Serialize for FailingSerializeClaims {
    fn serialize<S>(&self, _serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        Err(ser::Error::custom("serialize_boom"))
    }
}
