use super::InspectionOutput;
use crate::{OutputContext, OutputFormatError, OutputFormatRegistry};
/// A semantic built-in inspection result and its explicitly selected format.
pub struct Inspection {
    /// Individual built-in result; serialized directly, without an extra enum wrapper.
    pub output: InspectionOutput,
    /// Requested global output-format ID, if supplied in the application's schema.
    pub requested_format: Option<String>,
}

impl Inspection {
    /// Render an inspection through the same output-format registry as normal
    /// command results. Hosts may instead match on `output` to present it.
    pub fn render(
        &self,
        registry: &OutputFormatRegistry,
        context: OutputContext,
    ) -> Result<String, OutputFormatError> {
        let format = self.requested_format.as_deref().unwrap_or("auto");
        match &self.output {
            InspectionOutput::Help(value) => registry.render(
                format,
                value,
                context,
                Some(&|value, color| value.render(color)),
            ),
            InspectionOutput::Version(value) => {
                registry.render(format, value, context, Some(&|value, _| value.render()))
            }
            InspectionOutput::ShapeList(value) => registry.render(
                format,
                value,
                context,
                Some(&|value, color| value.render(color)),
            ),
            InspectionOutput::ShapeShow(value) => registry.render(
                format,
                value,
                context,
                Some(&|value, color| value.render(color)),
            ),
        }
    }
    /// Write the selected typed inspection to a host-owned writer. JSON and
    /// custom writer formats stream without changing payload framing.
    pub fn write(
        &self,
        writer: &mut dyn std::io::Write,
        registry: &OutputFormatRegistry,
        context: OutputContext,
    ) -> Result<(), OutputFormatError> {
        let format = self.requested_format.as_deref().unwrap_or("auto");
        match &self.output {
            InspectionOutput::Help(value) => registry.write(
                writer,
                format,
                value,
                context,
                Some(&|value, color| value.render(color)),
            ),
            InspectionOutput::Version(value) => registry.write(
                writer,
                format,
                value,
                context,
                Some(&|value, _| value.render()),
            ),
            InspectionOutput::ShapeList(value) => registry.write(
                writer,
                format,
                value,
                context,
                Some(&|value, color| value.render(color)),
            ),
            InspectionOutput::ShapeShow(value) => registry.write(
                writer,
                format,
                value,
                context,
                Some(&|value, color| value.render(color)),
            ),
        }
    }
}
