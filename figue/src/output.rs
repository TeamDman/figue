//! Format registration and typed output receipts. The caller owns its writer,
//! terminal and stderr progress; rendering never prints or exits.
use facet::Facet;
use facet_pretty::{ColorMode, PrettyPrinter};
use facet_reflect::Peek;
use owo_colors::OwoColorize;
use std::{collections::BTreeMap, fmt, io::Write, sync::Arc};

/// The canonical shape key attached to an explicitly boxed result.
#[derive(Debug, Clone, PartialEq, Eq, Facet)]
pub struct OutputShape {
    /// Canonical or module-qualified semantic type name.
    pub name: String,
    /// Resolved Taxon structural schema ID (hex), never a provisional ID.
    /// None if the shape cannot be projected without a dynamic fallback.
    pub taxon_schema_id: Option<String>,
}
impl OutputShape {
    /// Derive a shape identity from real Facet metadata.
    pub fn of<T: Facet<'static>>() -> Self {
        Self::from_shape(T::SHAPE)
    }

    /// Project the full reachable graph and resolve all provisional IDs.
    pub fn from_shape(shape: &'static facet_core::Shape) -> Self {
        let entry = crate::ShapeEntry::new(shape);
        let graph = facet_core::taxon_bridge::schemas_of(shape);
        // Dynamic is also the bridge's opaque fallback. Be conservative: do not
        // advertise a structural identity as exact when this distinction is lost.
        let taxon_schema_id = if graph.iter().any(|s| matches!(s.kind, taxon::Kind::Dynamic)) {
            None
        } else {
            taxon::resolve_ids(graph).first().map(|s| s.id.to_string())
        };
        Self {
            name: entry.qualified_name.unwrap_or(entry.name),
            taxon_schema_id,
        }
    }
}

/// A typed result and its shape. Only emitted by explicitly boxed formats.
#[derive(Debug, Clone, Facet)]
pub struct OutputReceipt<T> {
    /// Type identity.
    pub shape: OutputShape,
    /// Unaltered typed value.
    pub value: T,
}

/// Information about a registered output format.
#[derive(Debug, Clone, PartialEq, Eq, Facet)]
pub struct OutputFormatInfo {
    /// Stable kebab-case ID, used by `--output-format`.
    pub id: String,
    /// Human-readable explanation.
    pub description: String,
    /// Content type useful to downstream tools; not a trust guarantee.
    pub media_type: String,
}

/// Explicit host output destination/capability. Figue does not inspect stdout
/// or alter process-global color settings in the renderer.
#[derive(Debug, Clone, Copy, Default)]
pub struct OutputContext {
    /// True if the writer is an interactive terminal.
    pub is_terminal: bool,
    /// True if host's automatic color policy permits styling.
    pub color: bool,
}

/// Format registration, selection, serialization or writer error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputFormatError(String);
impl OutputFormatError {
    /// Construct an error from a host-supplied renderer diagnostic.
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}
impl fmt::Display for OutputFormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for OutputFormatError {}

type CustomFormat = Arc<
    dyn for<'a> Fn(Peek<'a, 'static>, OutputContext) -> Result<String, OutputFormatError>
        + Send
        + Sync,
>;

/// Registry of built-in and host-defined output format IDs. The format
/// registry is independent of the command registry and Facet shape registry.
pub struct OutputFormatRegistry {
    info: BTreeMap<String, OutputFormatInfo>,
    custom: BTreeMap<String, CustomFormat>,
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

    /// Register a host-defined renderer (e.g. csv or Mermaid). Reserved built-in
    /// and previously registered IDs cannot be replaced. Renderers inspect the
    /// value with Facet, and can reject shapes they do not support.
    pub fn register(
        &mut self,
        info: OutputFormatInfo,
        render: impl for<'a> Fn(Peek<'a, 'static>, OutputContext) -> Result<String, OutputFormatError>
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

    /// Advertise the registry's format IDs on a declared top-level
    /// `--output-format` string argument, so help and completion use the same
    /// catalogue. The actual argument remains a String/Option<String>; the
    /// renderer validates names, and consumers can call resolve before work.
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

    /// Render a typed value. A per-shape text renderer may be supplied by the
    /// host; it receives the requested styling mode (`ansi` always true).
    /// The host renderer is trusted code, and must treat values as data.
    pub fn render<T: Facet<'static> + 'static>(
        &self,
        format: &str,
        value: &T,
        context: OutputContext,
        text: Option<&dyn Fn(&T, bool) -> String>,
    ) -> Result<String, OutputFormatError> {
        self.render_named(format, value, context, text, None)
    }

    /// Render with an optional canonical shape-name override, for a host with
    /// an existing named shape registry. The Taxon ID is still derived.
    pub fn render_named<T: Facet<'static> + 'static>(
        &self,
        format: &str,
        value: &T,
        context: OutputContext,
        text: Option<&dyn Fn(&T, bool) -> String>,
        canonical_name: Option<&str>,
    ) -> Result<String, OutputFormatError> {
        let renderer = |color| text.expect("renderer exists")(value, color);
        let renderer = text.map(|_| &renderer as &dyn Fn(bool) -> String);
        self.render_peek(format, Peek::new(value), context, renderer, canonical_name)
    }

    /// Render an actual reflected value without downcasting or JSON parsing.
    /// The optional text callback can capture its own typed or erased value.
    pub fn render_peek(
        &self,
        format: &str,
        value: Peek<'_, 'static>,
        context: OutputContext,
        text: Option<&dyn Fn(bool) -> String>,
        canonical_name: Option<&str>,
    ) -> Result<String, OutputFormatError> {
        let format = self.resolve(format, context)?;
        if let Some(render) = self.custom.get(format) {
            return render(value, context);
        }
        let json_error = |error: facet_json::SerializeError<facet_json::JsonSerializeError>| {
            OutputFormatError::new(error.to_string())
        };
        match format {
            "json" => facet_json::peek_to_string_pretty(value).map_err(json_error),
            "json-short" => facet_json::peek_to_string(value).map_err(json_error),
            "text" | "ansi" => {
                let color = format == "ansi" || (context.is_terminal && context.color);
                Ok(if let Some(render) = text {
                    render(color)
                } else {
                    let plain = terminal_safe(&pretty_peek(value));
                    if color {
                        plain.cyan().to_string()
                    } else {
                        plain
                    }
                })
            }
            "facet" => Ok(pretty_peek(value)),
            "facet-short" => Ok(compact_facet(&pretty_peek(value))),
            "json-boxed" | "json-boxed-short" | "facet-boxed" | "facet-boxed-short" => {
                let mut shape = OutputShape::from_shape(value.shape());
                if let Some(name) = canonical_name {
                    shape.name = name.to_owned();
                }
                match format {
                    // Serialize both fields directly from their typed values.
                    // Building the envelope around those serialized values
                    // avoids converting numeric lexemes (including i128) to
                    // dynamic JSON, and does not require cloning T.
                    "json-boxed" => {
                        let shape = facet_json::to_string_pretty(&shape).map_err(json_error)?;
                        let value = facet_json::peek_to_string_pretty(value).map_err(json_error)?;
                        Ok(format!(
                            "{{\n  \"shape\": {},\n  \"value\": {}\n}}",
                            indent_json(&shape),
                            indent_json(&value)
                        ))
                    }
                    "json-boxed-short" => {
                        let shape = facet_json::to_string(&shape).map_err(json_error)?;
                        let value = facet_json::peek_to_string(value).map_err(json_error)?;
                        Ok(format!("{{\"shape\":{shape},\"value\":{value}}}"))
                    }
                    "facet-boxed" | "facet-boxed-short" => {
                        let boxed = format!(
                            "OutputReceipt {{\n  shape: {},\n  value: {},\n}}",
                            pretty(&shape),
                            pretty_peek(value)
                        );
                        Ok(if format == "facet-boxed-short" {
                            compact_facet(&boxed)
                        } else {
                            boxed
                        })
                    }
                    _ => unreachable!(),
                }
            }
            _ => unreachable!("resolve validates the registry"),
        }
    }

    /// Render and write to a host-owned writer. No trailing newline or flush
    /// is implicit so callers can select framing and cancellation.
    pub fn write<T: Facet<'static> + 'static>(
        &self,
        writer: &mut dyn Write,
        format: &str,
        value: &T,
        context: OutputContext,
        text: Option<&dyn Fn(&T, bool) -> String>,
    ) -> Result<(), OutputFormatError> {
        writer
            .write_all(self.render(format, value, context, text)?.as_bytes())
            .map_err(|error| OutputFormatError::new(error.to_string()))
    }
}

fn indent_json(text: &str) -> String {
    // JSON string newlines are escaped; actual line breaks are layout only.
    text.replace('\n', "\n  ")
}

fn pretty<'facet, T: Facet<'facet>>(value: &T) -> String {
    pretty_peek(Peek::new(value))
}

fn pretty_peek(value: Peek<'_, '_>) -> String {
    PrettyPrinter::new()
        .with_colors(ColorMode::Never)
        .format_peek(value)
}

/// Escape terminal control characters in data before adding application styles.
/// Preserve human-readable line breaks and tabs.
pub(crate) fn terminal_safe(text: &str) -> String {
    let mut safe = String::new();
    for ch in text.chars() {
        if ch.is_control() && !matches!(ch, '\n' | '\t') {
            safe.extend(ch.escape_default());
        } else {
            safe.push(ch);
        }
    }
    safe
}

/// Compact only the layout of Facet reflection. A raw or quoted literal may
/// contain arbitrary whitespace; preserve its content rather than joining
/// the pretty printer's lines blindly.
fn compact_facet(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    let mut quote = None;
    let mut raw_hashes = 0usize;
    let mut space = false;
    while let Some(ch) = chars.next() {
        if let Some(delimiter) = quote {
            out.push(ch);
            if delimiter == '\'' && ch == '\\' {
                if let Some(escaped) = chars.next() {
                    out.push(escaped);
                }
                continue;
            }
            if ch == delimiter {
                if raw_hashes > 0 {
                    let mut remaining = raw_hashes;
                    while remaining > 0 && chars.peek() == Some(&'#') {
                        out.push(chars.next().unwrap());
                        remaining -= 1;
                    }
                    if remaining != 0 {
                        continue;
                    }
                }
                quote = None;
            }
            continue;
        }
        if ch.is_whitespace() {
            space = true;
            continue;
        }
        if space && !out.is_empty() {
            out.push(' ');
        }
        space = false;
        if ch == '"' {
            quote = Some('"');
            raw_hashes = out.chars().rev().take_while(|c| *c == '#').count();
        } else if ch == '\'' {
            // PrettyPrinter uses Rust-like char literals.
            quote = Some('\'');
            raw_hashes = 0;
        }
        out.push(ch);
    }
    out
}
