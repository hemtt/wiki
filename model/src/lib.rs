mod branch;
mod call;
mod command;
mod config;
mod event_handler;
mod function;
mod locality;
mod param;
mod r#return;
mod since;
mod stringtable;
mod syntax;
mod value;
mod version;

#[cfg(feature = "parser")]
pub mod parser;

pub const BRANCH: &str = "dist";

pub use branch::Branch;
pub use call::{Arg, Call};
pub use command::Command;
pub use config::{ConfigProperty, ConfigReference, ConfigType, ConfigValue};
pub use event_handler::{EventHandler, EventHandlerNamespace, ParsedEventHandler};
pub use function::Function;
pub use locality::Locality;
pub use param::{Param, ParamItem};
pub use r#return::Return;
pub use since::Since;
pub use stringtable::{Stringtable, StringtableKey};
pub use syntax::Syntax;
pub use value::{ArraySizedElement, NumberEnumValue, OneOfValue, StringEnumValue, Value};
pub use version::Version;
