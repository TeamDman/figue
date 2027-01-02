use super::Inspection;
use crate::DriverOutput;
/// A parsed command or a side-effect-free inspection result.
pub enum ParseOutcome<T> {
    /// Fully validated invocation and its standard driver report.
    Invoke(Box<DriverOutput<T>>),
    /// A built-in inspection that does not require a complete invocation.
    Inspect(Box<Inspection>),
}
