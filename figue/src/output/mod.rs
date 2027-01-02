//! Format registration and typed output receipts. The caller owns its writer,
//! terminal and stderr progress; rendering never prints or exits.
mod format_text;
mod indent_writer;
mod literal_ranges;
mod output_context;
mod output_format_error;
mod output_format_info;
mod output_format_registry;
mod output_receipt;
mod output_shape;

pub(crate) use format_text::terminal_safe;
pub use output_context::OutputContext;
pub use output_format_error::OutputFormatError;
pub use output_format_info::OutputFormatInfo;
pub use output_format_registry::{
    OutputFormatRegistry, OutputTextRenderer, ReflectedTextRenderer, ReflectedTextWriter,
};
pub use output_receipt::OutputReceipt;
pub use output_shape::OutputShape;
