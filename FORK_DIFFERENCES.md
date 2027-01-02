# Teamy Figue fork differences

This document describes `teamy-figue` **6.0.0-rc.10** relative to upstream
Figue **5.0.0-rc.6** at
[`4780161`](https://github.com/bearcove/figue/commit/47801613b720a7d5a05a9c8222d90104331823e2).
The exact upstream base is also recorded in `workspace.metadata.teamy`.

## Package identity and versions

The published packages are `teamy-figue` and `teamy-figue-attrs`, with canonical
Rust library names `figue` and `figue_attrs`. Figue is 6.0.0-rc.10; its attributes companion is 6.0.0-rc.7.
The exact Facet dependency versions are in Cargo.toml. The serializers preserve
original I/O error payloads and support caller-owned writers; application
writers own cooperative cancellation and terminal management.
Teamy version numbers do not promise interchangeability with upstream.
Breaking changes for fork consumers still require an appropriate fork release.

## Changes in this checkout

- CommandRegistry composes independent typed command-only families into an
  optional host subcommand field. A transactional mount checks all conflicts
  before modifying the schema. Dispatch and effects remain app-owned.
- Driver::run_inspected and run_inspected_with return a typed invocation or a
  boxed semantic Inspection (CliHelpOutput, CliVersionOutput, CliShapeListOutput,
  CliShapeShowOutput). These inspections do not read config sources or require
  valid work operands. Legacy Driver::run remains available. Bare version is an
  alias where there is no competing command/alias or positional operand.
- help list is a compact catalogue: named options are hoisted only when the
  same declaration has the same effective spellings at every listed invocation.
  help list --short keeps established plain paths in legacy output. Individual
  command help retains the USAGE, ARGUMENTS, OPTIONS, and COMMANDS sections.
  Direct describe_cli_help accepts canonical paths and aliases, returning an
  explicit HelpPathError when the path cannot be resolved.
- OutputFormatRegistry is independent of the command registry. Bind its IDs to
  a declared top-level String/Option<String> --output-format argument with
  formats.bind(&mut config.schema). Help and shell completions share choices;
  invalid IDs are rejected before invocation, including merged config, env,
  and defaults. Pure inspection deliberately does not open config files.
- Shared formats: auto, text, ansi, json, json-short, json-boxed,
  json-boxed-short, facet, facet-short, facet-boxed, facet-boxed-short. Auto
  selects terminal text or unboxed pretty JSON for pipes. ANSI explicitly
  enables styling. Boxed JSON directly serializes typed shape identity and value
  without dynamic JSON conversion. Taxon IDs resolve the full projected graph
  and are absent for graphs with a dynamic fallback. Applications may register
  additional string renderers or streaming writers (register_writer) and
  supply canonical type names; write_peek keeps I/O errors typed, leaves framing
  and flushing host-owned, and streams JSON directly. Facet text may buffer
  layout. The type-erased Peek
  adapter works without downcasting. No writer, terminal or process ownership is
  assumed. The Facet compact format is reflection display, preserving literal
  whitespace; JSON remains the lossless transport.
- ConfigBuilder::version_metadata supplies optional typed semver, Git URL,
  revision, branch, checkout state, and build timestamp. Legacy version display
  remains intact; no metadata is guessed from text.
- See [the executable example](figue/examples/typed_contract.rs) and
  [contract integration tests](figue/tests/typed_contract.rs).

- `Shell::PowerShell` generates a native completer through `--completions
  powershell` or `--completions pwsh`. See the [PowerShell setup
  instructions](figue/README.md#powershell-completions). Enum help and
  completion choices include native Facet aliases.

## Changes carried on teamy-main

- Terminal and HTML help reject invalid command paths instead of describing a
  partially parsed command. Valid help requests still bypass invalid work
  arguments and configuration, and version requests remain path-independent.
- Help retains detailed Markdown documentation while presenting wrapped
  paragraph summaries in terminal output.
- Nested command help includes inherited options and handles subcommands
  literally named `command` without selecting the wrong help scope.
- Transparent scalar arguments retain their scalar parsing and configuration
  schema contracts.
- `to_args` serializes UTF-8 PathBuf values and preserves conversion errors.
- Arbitrary checking helpers compare reflected structure without requiring CLI
  schemas to implement `PartialEq` or `Debug`; comparison failures identify the
  differing or unsupported field.
- Driver outcomes and outputs can map the parsed value while retaining reports
  and configuration extraction metadata.
- Help can retain a consumer root type's documentation and command source hints
  when an internal parsing wrapper adds builtin flags.
- `FigueBuiltins` implements `PartialEq` and `Eq`.
- The dependency graph uses TeamDman's Facet fork, including reflected Cow
  construction and native enum variant alias handling.

## Behavior now shared with upstream

Earlier Teamy releases introduced named flag aliases, subcommand aliases,
optional-value named flags represented by `Option<Option<T>>`, schema-driven
`to_args`, arbitrary checking helpers, recursive `help list`, implementation
source hints, and Windows program-name handling. Much of this behavior is now
present in the newer upstream base restored from the Facet monorepo. These
features remain useful, but are not evidence that the current fork differs
from upstream in each case.

Keep this document current when fork behavior changes or an upstream release
incorporates an equivalent fix. The full source history is retained under the
legacy archive branch; the active workspace uses the upstream standalone
layout rather than the older bundled `crates/facet-format` copy.
