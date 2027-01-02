//! Host-owned output rendering and typed inspection using Figue's registries.
use facet::Facet;
use figue::{
    CommandRegistry, FigueBuiltins, OutputContext, OutputFormatInfo, OutputFormatRegistry,
    ParseOutcome, builder,
};
use std::io::{IsTerminal, Write};

#[derive(Facet)]
struct Cli {
    #[facet(flatten)]
    builtins: FigueBuiltins,
    /// Output format from the application registry.
    #[facet(figue::named, figue::short = 'o', default)]
    output_format: Option<String>,
    #[facet(figue::subcommand)]
    command: Option<Command>,
}

#[derive(Facet)]
#[repr(u8)]
enum Command {
    /// Return a typed status.
    Status,
}

#[derive(Facet)]
struct Inventory {
    /// Required source to inspect.
    #[facet(figue::named)]
    source: String,
}

#[derive(Facet)]
struct Status {
    label: String,
    femtoseconds: i128,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut commands = CommandRegistry::new();
    commands.register::<Inventory>("inventory", &["inv"])?;
    let mut formats = OutputFormatRegistry::new();
    formats.register(
        OutputFormatInfo {
            id: "report-csv".into(),
            description: "CSV status".into(),
            media_type: "text/csv".into(),
        },
        |peek, _| {
            let value = peek
                .get::<Status>()
                .map_err(|e| figue::OutputFormatError::new(e.to_string()))?;
            Ok(format!(
                "label,femtoseconds\n{},{}",
                value.label, value.femtoseconds
            ))
        },
    )?;
    let mut config = builder::<Cli>()?
        .cli(|cli| cli.args(std::env::args().skip(1)).strict())
        .help(|help| help.program_name("typed-contract").version("0.1.0"))
        .shape(|shape| {
            shape
                .shapes([Status::SHAPE])
                .resolver(|_| Some(Status::SHAPE))
        })
        .build();
    formats.bind(&mut config.schema)?;
    let context = OutputContext {
        is_terminal: std::io::stdout().is_terminal(),
        color: std::env::var_os("NO_COLOR").is_none(),
    };
    let result = commands.run_inspected(config)?;
    match result {
        Ok(ParseOutcome::Inspect(inspection)) => {
            let mut stdout = std::io::stdout().lock();
            inspection.write(&mut stdout, &formats, context)?;
            writeln!(stdout)?;
        }
        Ok(ParseOutcome::Invoke(output)) => {
            let parsed = output.get();
            // Logs and progress remain strictly separate from the final result.
            eprintln!("progress: fixture");
            let label = parsed
                .family
                .as_ref()
                .and_then(|family| family.downcast_ref::<Inventory>())
                .map(|inventory| inventory.source.clone())
                .unwrap_or_else(|| "Québec — 🐯".into());
            let status = Status {
                label,
                femtoseconds: i128::MAX,
            };
            let mut stdout = std::io::stdout().lock();
            formats.write(
                &mut stdout,
                parsed.host.output_format.as_deref().unwrap_or("auto"),
                &status,
                context,
                None,
            )?;
            writeln!(stdout)?;
        }
        Err(figue::DriverError::Completions { script }) => print!("{script}"),
        Err(error) => return Err(Box::new(error)),
    }
    Ok(())
}
