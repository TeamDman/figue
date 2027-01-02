use super::{CommandFamily, CommandRegistryError, RegisteredInvocation, SelectedFamily};
use crate::{
    Config, ConfigValue, ConfigValueDeserializeError, Driver, DriverOutcome, Schema,
    from_config_value,
};
use facet_core::Facet;
use std::collections::BTreeMap;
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
