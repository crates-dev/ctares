use super::*;
#[derive(Clone, Data, Debug, New)]
pub struct Skipped {
    pub(crate) name: String,
    #[new(skip)]
    #[get(type(copy))]
    pub(crate) schema: u8,
}

#[derive(Clone, Data, Debug, New)]
pub struct NoSkip {
    pub(crate) name: String,
    #[get(type(copy))]
    pub(crate) count: u8,
}

#[derive(Clone, CustomDebug, Data, DisplayDebug, New)]
pub struct FullDerived<T>
where
    T: Clone + Debug + Default,
{
    #[get(type(copy))]
    #[set(type(Into<u64>))]
    pub(crate) id: u64,
    #[set(type(AsRef<str>))]
    pub(crate) label: String,
    #[get(type(clone))]
    #[new(skip)]
    pub(crate) value: T,
    #[debug(skip)]
    #[get(skip)]
    #[get_mut(skip)]
    #[set(skip)]
    #[new(skip)]
    pub(crate) secret: String,
}

#[derive(Clone, CustomDebug, Data, DisplayDebugFormat, New)]
pub struct TupleDerived<T>(
    #[get(type(copy))] pub(crate) u32,
    #[set(type(AsRef<str>))] pub(crate) String,
    #[debug(skip)]
    #[new(skip)]
    pub(crate) Option<T>,
)
where
    T: Clone + Debug;
