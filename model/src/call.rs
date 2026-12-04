use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
#[derive(ts_rs::TS)]
#[ts(export)]
pub enum Arg {
    Item(String),
    Array(Vec<Self>),
    InfiniteItem(Box<Self>),
    InfiniteFlat(Vec<Self>),
}

impl Arg {
    pub fn names(&self) -> Vec<String> {
        match self {
            Self::Item(name) => vec![name.clone()],
            Self::Array(args) | Self::InfiniteFlat(args) => {
                args.iter().flat_map(Self::names).collect()
            }
            Self::InfiniteItem(arg) => arg.names(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub enum Call {
    Nular,
    Unary(Arg),
    Binary(Arg, Arg),
}

impl Call {
    #[must_use]
    pub const fn is_nular(&self) -> bool {
        matches!(self, Self::Nular)
    }

    #[must_use]
    pub const fn is_unary(&self) -> bool {
        matches!(self, Self::Unary(_))
    }

    #[must_use]
    pub const fn is_binary(&self) -> bool {
        matches!(self, Self::Binary(_, _))
    }
}

impl Arg {
    /// A canonical text form, used to match a syntax argument to a parameter
    /// documented under the same literal (`|p2= [type,class]: [[Array]]`).
    #[must_use]
    pub fn to_text(&self) -> String {
        match self {
            Self::Item(name) => name.trim().to_string(),
            Self::Array(items) => format!(
                "[{}]",
                items
                    .iter()
                    .map(Self::to_text)
                    .collect::<Vec<_>>()
                    .join(",")
            ),
            Self::InfiniteItem(item) => format!("{},...", item.to_text()),
            Self::InfiniteFlat(items) => format!(
                "{},...",
                items
                    .iter()
                    .map(Self::to_text)
                    .collect::<Vec<_>>()
                    .join(",")
            ),
        }
    }
}
