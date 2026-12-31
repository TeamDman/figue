# teamy-figue

This is **TeamDman's fork of [upstream Figue](https://github.com/bearcove/figue)**,
originally created by Amos Wenger. `teamy-figue` is a separate crate
package, using the Teamy Facet fork throughout its dependency graph. The
Rust library is still named `figue`; upstream and fork Facet types are
separate identities. Use upstream `figue` unless you need this fork.

```toml
[dependencies]
facet = { package = "teamy-facet", version = "=0.50.0-rc.10" }
figue = { package = "teamy-figue", version = "=6.0.0-rc.8" }
facet-pretty = { package = "teamy-facet-pretty", version = "=0.50.0-rc.8" }
```

The prepared 6.0.0-rc.8 release is based on upstream 5.0.0-rc.6 and uses
Teamy Facet 0.50.0-rc.10, Core/Reflect 0.50.0-rc.8, Format
0.50.0-rc.11, JSON 0.50.0-rc.12, and Figue Attrs
6.0.0-rc.6. All interacting consumers must share the new Core identity.
`PathBuf` serializes through its type-owned Cow proxy; UTF-8 path values avoid
a text copy, while the proxy holder and map keys can still allocate. Low-level
`OwnedPeek` inspection now uses `with_peek` callbacks rather than `as_peek()`;
invariant and contravariant proxy shapes are rejected.
See the [fork overview](https://github.com/TeamDman/figue/blob/teamy-main/README.md)
and [maintained differences](https://github.com/TeamDman/figue/blob/teamy-main/FORK_DIFFERENCES.md).

[![crates.io](https://img.shields.io/crates/v/teamy-figue.svg)](https://crates.io/crates/teamy-figue)
[![documentation](https://docs.rs/teamy-figue/badge.svg)](https://docs.rs/teamy-figue)
[![MIT/Apache-2.0 licensed](https://img.shields.io/crates/l/teamy-figue.svg)](https://github.com/bearcove/figue/blob/main/LICENSE-MIT)

figue (pronounced 'fig', like the fruit) provides configuration parsing from
CLI arguments, environment variables, and config files, a bit like
[figment](https://docs.rs/figment/latest/figment/) but based on facet
reflection:

```rust
use facet_pretty::FacetPretty;
use facet::Facet;
use figue as args;

#[derive(Facet)]
struct Args {
    #[facet(args::positional)]
    path: String,

    #[facet(args::named, args::short = 'v')]
    verbose: bool,

    #[facet(args::named, args::short = 'j')]
    concurrency: usize,
}

# fn main() -> Result<(), Box<dyn std::error::Error>> {
let args: Args = figue::from_slice(&["--verbose", "-j", "14", "example.rs"]).into_result()?.value;
eprintln!("args: {}", args.pretty());
Ok(())
# }
```

The entry point of figue is [`builder`] — let yourself be guided from there.

## PowerShell completions

For a CLI built from this checkout, flatten `figue::FigueBuiltins` into the
argument struct to expose `--completions`. Replace `myapp` with the name of
your trusted executable. Save its output in a local file, inspect it, then
dot-source it in the session where you want completions.

```powershell
myapp --completions pwsh | Set-Content -Encoding utf8 -LiteralPath .\myapp-completions.ps1
if ($LASTEXITCODE -ne 0) { throw 'Completion generation failed' }
Get-Content -LiteralPath .\myapp-completions.ps1
. .\myapp-completions.ps1
```

`--completions powershell` produces the same script. Omitting the shell uses
environment detection, including `SHELL` paths ending in `pwsh` or `powershell`
with an optional `.exe`. Prefer the explicit spelling when `SHELL` is unset
or points at another shell.

Type `myapp --completions p` and press Tab. The native completer uses the
generated command tree, including subcommand aliases, inherited options,
enum values, config paths and any enabled shape catalogue. It registers
the configured program name and the executable name, each with and without
`.exe`, plus aliases already defined for that executable.
It does not start the CLI on Tab or edit your profile. Dot-source the file
again in a new session and regenerate it when the CLI changes.

PowerShell 7 supports short option prefixes and attached values. In Windows
PowerShell 5.1, start a long option with at least one letter (e.g. `--he`)
or put a space after a short option to complete its value. The older host
skips native completion for some tokens such as a bare `--`. Loading a
local script requires an execution policy that permits it.

Library callers can use `figue::generate_completions_for_shape(Args::SHAPE,
figue::Shell::PowerShell, "myapp")`. Use the driver to include the application's
opt-in `--shape` flag and `shape list` / `shape show` commands.

## Color

Color is enabled by default if the terminal supports it. It is disabled when the
[`NO_COLOR`](https://no-color.org) environment variable is set.

## Upstream sponsors

Thanks to all individual sponsors:

<p> <a href="https://github.com/sponsors/fasterthanlime">
<picture>
<source media="(prefers-color-scheme: dark)" srcset="https://github.com/bearcove/figue/raw/main/static/sponsors-v3/github-dark.svg">
<img src="https://github.com/bearcove/figue/raw/main/static/sponsors-v3/github-light.svg" height="40" alt="GitHub Sponsors">
</picture>
</a> <a href="https://patreon.com/fasterthanlime">
    <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://github.com/bearcove/figue/raw/main/static/sponsors-v3/patreon-dark.svg">
    <img src="https://github.com/bearcove/figue/raw/main/static/sponsors-v3/patreon-light.svg" height="40" alt="Patreon">
    </picture>
</a> </p>

...along with corporate sponsors:

<p> <a href="https://aws.amazon.com">
<picture>
<source media="(prefers-color-scheme: dark)" srcset="https://github.com/bearcove/figue/raw/main/static/sponsors-v3/aws-dark.svg">
<img src="https://github.com/bearcove/figue/raw/main/static/sponsors-v3/aws-light.svg" height="40" alt="AWS">
</picture>
</a> <a href="https://zed.dev">
<picture>
<source media="(prefers-color-scheme: dark)" srcset="https://github.com/bearcove/figue/raw/main/static/sponsors-v3/zed-dark.svg">
<img src="https://github.com/bearcove/figue/raw/main/static/sponsors-v3/zed-light.svg" height="40" alt="Zed">
</picture>
</a> <a href="https://depot.dev?utm_source=facet">
<picture>
<source media="(prefers-color-scheme: dark)" srcset="https://github.com/bearcove/figue/raw/main/static/sponsors-v3/depot-dark.svg">
<img src="https://github.com/bearcove/figue/raw/main/static/sponsors-v3/depot-light.svg" height="40" alt="Depot">
</picture>
</a> </p>

...without whom this work could not exist.

## Special thanks

The facet logo was drawn by [Misiasart](https://misiasart.com/).

## License

Licensed under either of:

- Apache License, Version 2.0 ([LICENSE-APACHE](https://github.com/bearcove/figue/blob/main/LICENSE-APACHE) or <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](https://github.com/bearcove/figue/blob/main/LICENSE-MIT) or <http://opensource.org/licenses/MIT>)

at your option.
