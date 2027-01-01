//! Runtime registration of independent, typed command families.
//!
//! The registry composes the parser schema; dispatch, effects, authorisation and
//! asynchronous execution remain the host's responsibility.
use crate::{
    Config, ConfigValue, ConfigValueDeserializeError, Driver, DriverOutcome, Schema,
    from_config_value,
};
use facet_core::{Facet, Shape};
use facet_reflect::Peek;
use std::{any::Any, collections::BTreeMap, fmt};

/// A typed mount declaration. It contributes arguments, not an executor.
pub struct CommandFamily {
    name: String,
    aliases: Vec<String>,
    shape: &'static Shape,
    decode: fn(&ConfigValue) -> Result<Box<dyn FamilyValue>, ConfigValueDeserializeError>,
}

trait FamilyValue: Send + Sync {
    fn any(&self) -> &dyn Any;
    fn peek(&self) -> Peek<'_, 'static>;
}

impl<T: Facet<'static> + Send + Sync + 'static> FamilyValue for T {
    fn any(&self) -> &dyn Any {
        self
    }
    fn peek(&self) -> Peek<'_, 'static> {
        Peek::new(self)
    }
}

impl CommandFamily {
    /// Canonical command path segment.
    pub fn name(&self) -> &str {
        &self.name
    }
    /// Alternate command spellings.
    pub fn aliases(&self) -> &[String] {
        &self.aliases
    }
    /// Static Facet argument shape used for schema mounting and decoding.
    pub fn shape(&self) -> &'static Shape {
        self.shape
    }
}

/// A registry error (invalid/duplicate registration, or schema composition).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandRegistryError(String);
impl fmt::Display for CommandRegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for CommandRegistryError {}

/// Independently registered command families, ordered by canonical spelling.
#[derive(Default)]
pub struct CommandRegistry {
    families: BTreeMap<String, CommandFamily>,
}

impl CommandRegistry {
    /// Create an empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a typed family. Its shape must describe a command-only argument
    /// struct; mounts cannot introduce configuration roots or built-in flags.
    pub fn register<T: Facet<'static> + Send + Sync + 'static>(
        &mut self,
        name: &str,
        aliases: &[&str],
    ) -> Result<(), CommandRegistryError> {
        use heck::ToKebabCase as _;
        let mut spellings = std::collections::BTreeSet::new();
        for spelling in std::iter::once(name).chain(aliases.iter().copied()) {
            if spelling.is_empty() || spelling.to_kebab_case() != spelling {
                return Err(CommandRegistryError(format!(
                    "invalid command spelling {spelling:?}"
                )));
            }
            if !spellings.insert(spelling) || self.find(spelling).is_some() {
                return Err(CommandRegistryError(format!(
                    "duplicate command spelling {spelling:?}"
                )));
            }
        }
        let family = CommandFamily {
            name: name.to_owned(),
            aliases: aliases.iter().map(|alias| (*alias).to_owned()).collect(),
            shape: T::SHAPE,
            decode: |value| Ok(Box::new(from_config_value::<T>(value)?)),
        };
        self.families.insert(name.to_owned(), family);
        Ok(())
    }

    /// All registered families (in canonical name order).
    pub fn families(&self) -> impl Iterator<Item = &CommandFamily> {
        self.families.values()
    }

    /// Lookup by canonical spelling or alias.
    pub fn find(&self, name: &str) -> Option<&CommandFamily> {
        self.families.get(name).or_else(|| {
            self.families
                .values()
                .find(|family| family.aliases.iter().any(|alias| alias == name))
        })
    }

    /// Mount all families atomically. A conflict leaves the original schema
    /// unchanged. The host requires an optional top-level subcommand field.
    pub fn mount(&self, schema: &mut Schema) -> Result<(), CommandRegistryError> {
        let mut mounted = schema.clone();
        for family in self.families() {
            let aliases = family
                .aliases
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>();
            mounted
                .mount_top_level(&family.name, &aliases, family.shape)
                .map_err(|error| CommandRegistryError(error.to_string()))?;
        }
        *schema = mounted;
        Ok(())
    }

    /// Parse and decode a composed host configuration. The returned
    /// `DriverOutcome` retains typed help/version inspection and diagnostics.
    pub fn run<T: Facet<'static>>(
        &self,
        mut config: Config<T>,
    ) -> Result<DriverOutcome<RegisteredInvocation<T>>, CommandRegistryError> {
        self.mount(&mut config.schema)?;
        let command_field = config
            .schema
            .args()
            .subcommand_field_name()
            .map(str::to_owned);
        Ok(Driver::new(config).run_with(|value| self.decode_root(value, command_field.as_deref())))
    }

    /// Parse mounted commands and typed inspection outcomes. The nested result
    /// distinguishes registration errors from driver parsing/inspection.
    pub fn run_inspected<T: Facet<'static>>(
        &self,
        mut config: Config<T>,
    ) -> Result<
        Result<crate::ParseOutcome<RegisteredInvocation<T>>, crate::DriverError>,
        CommandRegistryError,
    > {
        self.mount(&mut config.schema)?;
        let command_field = config
            .schema
            .args()
            .subcommand_field_name()
            .map(str::to_owned);
        Ok(Driver::new(config)
            .run_inspected_with(|value| self.decode_root(value, command_field.as_deref())))
    }

    /// Decode a merged, mounted schema value. A registered family is decoded
    /// separately from the host's optional static enum.
    pub fn decode_root<T: Facet<'static>>(
        &self,
        value: &ConfigValue,
        command_field: Option<&str>,
    ) -> Result<RegisteredInvocation<T>, ConfigValueDeserializeError> {
        if let ConfigValue::Object(root) = value
            && let Some(field) = command_field
            && let Some(ConfigValue::Enum(selected)) = root.value.get(field)
            && let Some(family) = self.families.get(&selected.value.variant)
        {
            let mut host = root.clone();
            host.value.shift_remove(field);
            let mut args = root.clone();
            args.value = selected.value.fields.clone();
            args.span = selected.span;
            args.provenance = selected.provenance.clone();
            return Ok(RegisteredInvocation {
                host: from_config_value(&ConfigValue::Object(host))?,
                family: Some(SelectedFamily {
                    name: family.name.clone(),
                    shape: family.shape,
                    value: (family.decode)(&ConfigValue::Object(args))?,
                }),
            });
        }
        Ok(RegisteredInvocation {
            host: from_config_value(value)?,
            family: None,
        })
    }
}

/// Parsed host arguments and optional independently typed selected command.
pub struct RegisteredInvocation<T> {
    /// Host's own typed CLI and configuration fields.
    pub host: T,
    /// Registered command-family payload; absent for static host commands.
    pub family: Option<SelectedFamily>,
}

/// Type-erased, typed family payload. Hosts can dispatch on a canonical name,
/// downcast to the declared Rust type, or inspect it with Facet.
pub struct SelectedFamily {
    name: String,
    shape: &'static Shape,
    value: Box<dyn FamilyValue>,
}

impl SelectedFamily {
    /// Canonical family name (regardless of the spelling used to invoke it).
    pub fn name(&self) -> &str {
        &self.name
    }
    /// The family argument shape.
    pub fn shape(&self) -> &'static Shape {
        self.shape
    }
    /// Borrow the argument value with Facet reflection.
    pub fn peek(&self) -> Peek<'_, 'static> {
        self.value.peek()
    }
    /// Recover the typed payload if the requested type is correct.
    pub fn downcast_ref<T: 'static>(&self) -> Option<&T> {
        self.value.any().downcast_ref()
    }
}
