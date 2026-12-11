# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Teamy 6.0.0-rc.10 — 2026-12-11

- Mount typed top-level subcommands on a host schema with `Schema::mount_top_level` and decode them with `Driver::run_with`. Parsing, help, and completions share the composed schema.

### Teamy 6.0.0-rc.9 — 2026-11-26

- Align exact dependencies with the Jiff 1 Facet family and Figue Attrs rc.7. CLI syntax stays the same.

### Teamy 6.0.0-rc.8 — 2026-11-17

- Align exact dependencies with Facet rc.10, Core/Reflect rc.8, Format rc.11, JSON rc.12, and Figue Attrs rc.6. Adopt borrowed path serialization and safe proxy inspection without changing CLI semantics.



### Teamy 6.0.0-rc.7 — 2026-11-16

- Align exact dependencies with Facet/Error/Default rc.9 and JSON rc.11, including Figue Attrs rc.5. Preserve CLI behavior while sharing nongeneric enum metadata across consumers.


## [Teamy 6.0.0-rc.5] - 2026-10-20

- Update the exact Teamy Format and JSON dependencies to `0.50.0-rc.9`, retaining
  Facet core `0.50.0-rc.7` and Figue Attrs `6.0.0-rc.3`. This compatibility
  release supports incremental writer serialization and caller-owned cancellation
  without Cargo patches; Figue parsing behavior is unchanged.

## [Teamy 6.0.0-rc.3] - 2026-10-19

- Reject invalid command paths before showing terminal or HTML help, instead of
  silently displaying help for a partially parsed path. Help still bypasses
  invalid work arguments and configuration; version requests remain independent
  of the command path.

## [Teamy 6.0.0-rc.2] - 2026-10-13

- Map parsed values while retaining driver diagnostics and configuration extraction metadata.
- Support a consumer-owned help root when parsing an internal CLI wrapper, preserving root documentation and command source hints.
- Compare arbitrary round-trip values through Facet structure without requiring CLI schemas to implement `PartialEq`.
- Add `PartialEq` and `Eq` to `FigueBuiltins`.
- External exhaustive `HelpConfig` literals must add `root_shape: None` or use `..Default::default()` for the new optional metadata field.

## [Teamy 6.0.0-rc.1]

- Prepare the separately named TeamDman fork for crates.io with exact Teamy Facet 0.50.0-rc.7 dependencies and explicit fork documentation.
- Carry detailed Markdown help, inherited command options, transparent scalar parsing, PathBuf serialization, and nested `command` help fixes from the reviewed PR stack.

## [5.0.0-rc.6](https://github.com/bearcove/figue/compare/figue-v5.0.0-rc.5...figue-v5.0.0-rc.6) - 2026-08-20

### Other

- use the published Facet 0.50.0-rc.7 crate family


## [5.0.0-rc.5](https://github.com/facet-rs/facet/compare/figue-attrs-v5.0.0-rc.4...figue-attrs-v5.0.0-rc.5) - 2026-06-28

### Other

- updated the following local packages: facet

## [5.0.0-rc.4](https://github.com/facet-rs/facet/compare/figue-attrs-v5.0.0-rc.3...figue-attrs-v5.0.0-rc.4) - 2026-06-26

### Other

- updated the following local packages: facet

## [5.0.0-rc.3](https://github.com/facet-rs/facet/compare/figue-attrs-v5.0.0-rc.2...figue-attrs-v5.0.0-rc.3) - 2026-06-26

### Other

- updated the following local packages: facet

## [5.0.0-rc.2](https://github.com/facet-rs/facet/compare/figue-v5.0.0-rc.1...figue-v5.0.0-rc.2) - 2026-06-25

### Other

- content-quality pass across the ecosystem (consistency, structure, friendliness)
- fix cross-references between migrated guides (point at new subsite routes)
- move the CLI guide from facet/guide into figue's subsite
- extract ecosystem crate sections into their own subsites
- give the vendored products their own subsites

## [4.0.4](https://github.com/bearcove/figue/compare/figue-v4.0.3...figue-v4.0.4) - 2026-06-01

### Other

- Accept rootless single-root config files

## [4.0.3](https://github.com/bearcove/figue/compare/figue-v4.0.2...figue-v4.0.3) - 2026-05-18

### Other

- Only the first -- terminates option parsing
- Show parsed config + usage hint on CLI parse errors
- Allow $schema in properties

## [4.0.2](https://github.com/bearcove/figue/compare/figue-v4.0.1...figue-v4.0.2) - 2026-05-15

### Other

- Respect optional config roots ([#102](https://github.com/bearcove/figue/pull/102))
- Keep HTML help rooted at top level ([#101](https://github.com/bearcove/figue/pull/101))
- Validate CLI config overrides ([#99](https://github.com/bearcove/figue/pull/99))

## [4.0.1](https://github.com/bearcove/figue/compare/figue-v4.0.0...figue-v4.0.1) - 2026-05-09

### Other

- Improve config layering and HTML help navigation ([#94](https://github.com/bearcove/figue/pull/94))

## [4.0.0](https://github.com/bearcove/figue/compare/figue-v3.0.1...figue-v4.0.0) - 2026-05-09

### Other

- Add interactive HTML help ([#93](https://github.com/bearcove/figue/pull/93))
- Add built-in JSON Schema export ([#91](https://github.com/bearcove/figue/pull/91))

## [3.0.1](https://github.com/bearcove/figue/compare/figue-v3.0.0...figue-v3.0.1) - 2026-05-09

### Other

- Support multiple config roots ([#88](https://github.com/bearcove/figue/pull/88))
- fix #59 invalid shell error, fix #61 auto-detect shell

## [3.0.0](https://github.com/bearcove/figue/compare/figue-v2.0.6...figue-v3.0.0) - 2026-05-07

### Added

- add --[no-] negation support for boolean flags

### Other

- Fix nested config discovery and bool env coercion
- show help + Ariadne suggestion for missing CLI argument errors
- show subcommand-level help on missing subcommand/argument errors
- wrap long doc comments to respect HelpConfig::width

## [2.0.6](https://github.com/bearcove/figue/compare/figue-v2.0.5...figue-v2.0.6) - 2026-05-07

### Other

- upgrade facet-json to 0.46.1, add JsoncFormat

## [2.0.5](https://github.com/bearcove/figue/compare/figue-v2.0.4...figue-v2.0.5) - 2026-05-06

### Fixed

- resolve irrefutable let pattern warning in test
- propagate Vec coercion through flatten boundaries in enum variants

## [2.0.3](https://github.com/bearcove/figue/compare/figue-v2.0.2...figue-v2.0.3) - 2026-04-15

### Other

- update Cargo.toml dependencies

## [2.0.2](https://github.com/bearcove/figue/compare/figue-v2.0.1...figue-v2.0.2) - 2026-04-14

### Other

- update Cargo.toml dependencies

## [2.0.1](https://github.com/bearcove/figue/compare/figue-v2.0.0...figue-v2.0.1) - 2026-04-01

### Other

- Use kebab-case for flag names in help text ([#76](https://github.com/bearcove/figue/pull/76))
- Support short subcommand aliases as positional tokens ([#78](https://github.com/bearcove/figue/pull/78))
