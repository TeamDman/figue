use std::borrow::Cow;

/// High-level structural kind of a [`DescribedShapeType`](crate::DescribedShapeType).
#[derive(Debug, Clone, PartialEq, Eq, facet::Facet)]
#[repr(u8)]
pub enum DescribedShapeKind {
    /// Named struct or tuple struct.
    Struct,
    /// Unit struct with no fields.
    UnitStruct,
    /// Tuple type `(T0, T1, ...)`.
    Tuple,
    /// Enum type with one or more variants.
    Enum,
    /// Ordered sequence, list, fixed array, or slice.
    List,
    /// Unordered or ordered unique set.
    Set,
    /// Key-value map.
    Map,
    /// Optional value wrapper (`Option<T>`).
    Option,
    /// Fallible value wrapper (`Result<T, E>`).
    Result,
    /// Transparent wrapper that serializes as its inner wire type.
    Transparent {
        /// Display name of the wrapped inner type.
        inner: String,
    },
    /// Type that serializes through a Facet proxy representation.
    Proxy {
        /// Display name of the proxy wire type.
        proxy: String,
    },
    /// Dynamic value (such as arbitrary JSON).
    Dynamic,
    /// Scalar, primitive, or opaque leaf type.
    Scalar,
}

impl DescribedShapeKind {
    /// Return a concise human-readable label for this kind.
    pub fn label(&self) -> Cow<'_, str> {
        match self {
            Self::Struct => Cow::Borrowed("struct"),
            Self::UnitStruct => Cow::Borrowed("unit"),
            Self::Tuple => Cow::Borrowed("tuple"),
            Self::Enum => Cow::Borrowed("enum"),
            Self::List => Cow::Borrowed("list"),
            Self::Set => Cow::Borrowed("set"),
            Self::Map => Cow::Borrowed("map"),
            Self::Option => Cow::Borrowed("option"),
            Self::Result => Cow::Borrowed("result"),
            Self::Transparent { inner } => Cow::Owned(format!("transparent -> {inner}")),
            Self::Proxy { proxy } => Cow::Owned(format!("proxy -> {proxy}")),
            Self::Dynamic => Cow::Borrowed("dynamic"),
            Self::Scalar => Cow::Borrowed("scalar"),
        }
    }
}
