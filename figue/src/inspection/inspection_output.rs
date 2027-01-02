use super::{CliHelpOutput, CliShapeListOutput, CliShapeShowOutput, CliVersionOutput};
/// Semantic inspection dispatch. Each branch has a distinct output shape.
pub enum InspectionOutput {
    /// Command help, recursive catalogue, or short command paths.
    Help(CliHelpOutput),
    /// Program version information.
    Version(CliVersionOutput),
    /// Publicly registered shape catalogue.
    ShapeList(CliShapeListOutput),
    /// Description of a particular shape or command output.
    ShapeShow(CliShapeShowOutput),
}
