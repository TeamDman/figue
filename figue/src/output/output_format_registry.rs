use super::format_text::{compact_facet, indent_facet, pretty_peek, render_terminal};
use super::indent_writer::IndentWriter;
use super::{OutputContext, OutputFormatError, OutputFormatInfo, OutputShape};
use facet::Facet;
use facet_reflect::Peek;
use std::{collections::BTreeMap, io::Write, sync::Arc};

type CustomFormatWriter = Arc<
    dyn for<'a> Fn(
            Peek<'a, 'static>,
            OutputContext,
            &mut dyn Write,
        ) -> Result<(), OutputFormatError>
        + Send
        + Sync,
>;

/// A caller-owned text renderer that returns a String for a typed value.
pub type OutputTextRenderer<'a, T> = dyn Fn(&T, bool) -> String + 'a;
/// A caller-owned text renderer for a reflected value.
pub type ReflectedTextRenderer<'a> = dyn Fn(bool) -> String + 'a;
/// A caller-owned streaming terminal text renderer.
pub type ReflectedTextWriter<'a> =
    dyn Fn(&mut dyn Write, bool) -> Result<(), OutputFormatError> + 'a;

/// Registry of built-in and host-defined output format IDs. The format
/// registry is independent of the command registry and Facet shape registry.
pub struct OutputFormatRegistry {
    info: BTreeMap<String, OutputFormatInfo>,
    custom: BTreeMap<String, CustomFormatWriter>,
}

impl Default for OutputFormatRegistry {
    fn default() -> Self {
        let mut registry = Self {
            info: BTreeMap::new(),
            custom: BTreeMap::new(),
        };
        for (id, description, media_type) in [
            (
                "auto",
                "Text for terminals; unboxed JSON for pipes",
                "application/octet-stream",
            ),
            (
                "text",
                "Host's human-readable terminal presentation",
                "text/plain",
            ),
            (
                "ansi",
                "Human-readable presentation with explicit ANSI styling",
                "text/plain",
            ),
            ("json", "Pretty JSON", "application/json"),
            ("json-short", "Compact JSON", "application/json"),
            (
                "json-boxed",
                "Pretty JSON result with shape identity",
                "application/json",
            ),
            (
                "json-boxed-short",
                "Compact JSON result with shape identity",
                "application/json",
            ),
            ("facet", "Pretty Facet reflection", "text/plain"),
            ("facet-short", "Compact Facet reflection", "text/plain"),
            (
                "facet-boxed",
                "Pretty Facet result with shape identity",
                "text/plain",
            ),
            (
                "facet-boxed-short",
                "Compact Facet result with shape identity",
                "text/plain",
            ),
        ] {
            registry.info.insert(
                id.into(),
                OutputFormatInfo {
                    id: id.into(),
                    description: description.into(),
                    media_type: media_type.into(),
                },
            );
        }
        registry
    }
}

impl OutputFormatRegistry {
    /// Create the registry with the shared built-in formats.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a host-defined UTF-8 text renderer. Its output is written
    /// through the same registry path as streaming renderers.
    pub fn register(
        &mut self,
        info: OutputFormatInfo,
        render: impl for<'a> Fn(Peek<'a, 'static>, OutputContext) -> Result<String, OutputFormatError>
        + Send
        + Sync
        + 'static,
    ) -> Result<(), OutputFormatError> {
        self.register_writer(info, move |value, context, writer| {
            writer.write_all(render(value, context)?.as_bytes())?;
            Ok(())
        })
    }

    /// Register a host-defined streaming renderer. Reserved built-in or existing
    /// IDs cannot be overwritten. The caller owns the writer and can wrap it for
    /// cancellation or buffering. Renderer errors and original I/O errors propagate.
    pub fn register_writer(
        &mut self,
        info: OutputFormatInfo,
        render: impl for<'a> Fn(
            Peek<'a, 'static>,
            OutputContext,
            &mut dyn Write,
        ) -> Result<(), OutputFormatError>
        + Send
        + Sync
        + 'static,
    ) -> Result<(), OutputFormatError> {
        use heck::ToKebabCase as _;
        if info.id.is_empty()
            || info.id.to_kebab_case() != info.id
            || !info
                .id
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        {
            return Err(OutputFormatError::new(format!(
                "invalid output format ID {:?}",
                info.id
            )));
        }
        if self.info.contains_key(&info.id) {
            return Err(OutputFormatError::new(format!(
                "duplicate output format {:?}",
                info.id
            )));
        }
        self.custom.insert(info.id.clone(), Arc::new(render));
        self.info.insert(info.id.clone(), info);
        Ok(())
    }

    /// Advertise registry IDs on the declared top-level output-format argument.
    /// Help/completions share the runtime catalogue; validation precedes invocation.
    pub fn bind(&self, schema: &mut crate::Schema) -> Result<(), OutputFormatError> {
        schema.set_output_format_choices(self.info.keys().cloned().collect())
    }

    /// Deterministic descriptions suitable for help, completion and manifests.
    pub fn formats(&self) -> impl Iterator<Item = &OutputFormatInfo> {
        self.info.values()
    }

    /// Resolve automatic selection without performing any I/O.
    pub fn resolve<'a>(
        &self,
        format: &'a str,
        context: OutputContext,
    ) -> Result<&'a str, OutputFormatError> {
        if format == "auto" {
            return Ok(if context.is_terminal { "text" } else { "json" });
        }
        self.info
            .contains_key(format)
            .then_some(format)
            .ok_or_else(|| OutputFormatError::new(format!("unknown output format {format:?}")))
    }

    /// Render a typed value into a UTF-8 string, using an optional per-value
    /// terminal presentation. Prefer write_peek when the output may be large.
    pub fn render<T: Facet<'static> + 'static>(
        &self,
        format: &str,
        value: &T,
        context: OutputContext,
        text: Option<&OutputTextRenderer<'_, T>>,
    ) -> Result<String, OutputFormatError> {
        self.render_named(format, value, context, text, None)
    }

    /// Render with an optional canonical shape-name override. The Taxon ID
    /// is still derived from the actual reflected value.
    pub fn render_named<T: Facet<'static> + 'static>(
        &self,
        format: &str,
        value: &T,
        context: OutputContext,
        text: Option<&OutputTextRenderer<'_, T>>,
        canonical_name: Option<&str>,
    ) -> Result<String, OutputFormatError> {
        if let Some(text) = text {
            let renderer = |color| text(value, color);
            self.render_peek(
                format,
                Peek::new(value),
                context,
                Some(&renderer),
                canonical_name,
            )
        } else {
            self.render_peek(format, Peek::new(value), context, None, canonical_name)
        }
    }

    /// Render an actual reflected value without downcasting or dynamic JSON.
    pub fn render_peek(
        &self,
        format: &str,
        value: Peek<'_, 'static>,
        context: OutputContext,
        text: Option<&ReflectedTextRenderer<'_>>,
        canonical_name: Option<&str>,
    ) -> Result<String, OutputFormatError> {
        let mut buffer = Vec::new();
        if let Some(text) = text {
            let renderer = |writer: &mut dyn Write, color| {
                writer.write_all(text(color).as_bytes())?;
                Ok(())
            };
            self.write_peek(
                &mut buffer,
                format,
                value,
                context,
                Some(&renderer),
                canonical_name,
            )?;
        } else {
            self.write_peek(&mut buffer, format, value, context, None, canonical_name)?;
        }
        String::from_utf8(buffer).map_err(OutputFormatError::InvalidUtf8)
    }

    /// Write a typed value to a host-owned writer. JSON and registered writer
    /// formats stream without an intermediate payload String; no implicit
    /// newline or flush. The original I/O error kind and payload are preserved.
    pub fn write<T: Facet<'static> + 'static>(
        &self,
        writer: &mut dyn Write,
        format: &str,
        value: &T,
        context: OutputContext,
        text: Option<&OutputTextRenderer<'_, T>>,
    ) -> Result<(), OutputFormatError> {
        if let Some(text) = text {
            let renderer = |writer: &mut dyn Write, color| {
                writer.write_all(text(value, color).as_bytes())?;
                Ok(())
            };
            self.write_peek(
                writer,
                format,
                Peek::new(value),
                context,
                Some(&renderer),
                None,
            )
        } else {
            self.write_peek(writer, format, Peek::new(value), context, None, None)
        }
    }

    /// Stream an erased Facet value to the supplied writer. Explicit ANSI
    /// requests always pass true to the text renderer (even on pipes).
    /// Built-in Facet text rendering may buffer layout, while JSON serialization
    /// and custom writer formats do not. The caller decides framing/flush.
    pub fn write_peek(
        &self,
        writer: &mut dyn Write,
        format: &str,
        value: Peek<'_, 'static>,
        context: OutputContext,
        text: Option<&ReflectedTextWriter<'_>>,
        canonical_name: Option<&str>,
    ) -> Result<(), OutputFormatError> {
        let format = self.resolve(format, context)?;
        if let Some(render) = self.custom.get(format) {
            return render(value, context, writer);
        }
        match format {
            "json" => facet_json::peek_to_writer_std_pretty(writer, value)?,
            "json-short" => facet_json::peek_to_writer_std(writer, value)?,
            "text" | "ansi" => {
                let color = format == "ansi" || (context.is_terminal && context.color);
                if let Some(render) = text {
                    render(writer, color)?;
                } else {
                    writer.write_all(render_terminal(value, color).as_bytes())?;
                }
            }
            "facet" => writer.write_all(pretty_peek(value).as_bytes())?,
            "facet-short" => writer.write_all(compact_facet(&pretty_peek(value)).as_bytes())?,
            "json-boxed" | "json-boxed-short" | "facet-boxed" | "facet-boxed-short" => {
                let mut shape = OutputShape::from_shape(value.shape());
                if let Some(name) = canonical_name {
                    shape.name = name.to_owned();
                }
                match format {
                    "json-boxed" => {
                        writer.write_all(b"{\n  \"shape\": ")?;
                        facet_json::to_writer_std_pretty(IndentWriter::new(writer), &shape)?;
                        writer.write_all(b",\n  \"value\": ")?;
                        facet_json::peek_to_writer_std_pretty(IndentWriter::new(writer), value)?;
                        writer.write_all(b"\n}")?;
                    }
                    "json-boxed-short" => {
                        writer.write_all(b"{\"shape\":")?;
                        facet_json::to_writer_std(&mut *writer, &shape)?;
                        writer.write_all(b",\"value\":")?;
                        facet_json::peek_to_writer_std(&mut *writer, value)?;
                        writer.write_all(b"}")?;
                    }
                    "facet-boxed" | "facet-boxed-short" => {
                        let shape = pretty_peek(Peek::new(&shape));
                        let value = pretty_peek(value);
                        if format == "facet-boxed-short" {
                            write!(
                                writer,
                                "OutputReceipt {{ shape: {}, value: {} }}",
                                compact_facet(&shape),
                                compact_facet(&value)
                            )?;
                        } else {
                            write!(
                                writer,
                                "OutputReceipt {{\n  shape: {},\n  value: {},\n}}",
                                indent_facet(&shape),
                                indent_facet(&value)
                            )?;
                        }
                    }
                    _ => unreachable!("validated boxed output format"),
                }
            }
            _ => unreachable!("resolve validates registry"),
        }
        Ok(())
    }
}
