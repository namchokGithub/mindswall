use clap::{Args, Parser, Subcommand};
use mindswall_core::{
    config::Config,
    ipc::{self, Command as Control},
    random_image, scanner,
    service::run_slideshow,
    wallpaper::{SystemWallpaper, WallpaperSetter},
};
use std::{path::PathBuf, process::ExitCode};

#[derive(Parser)]
#[command(version, about = "Manage Windows desktop wallpapers")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}
#[derive(Subcommand)]
enum Command {
    Scan(Folders),
    Random(Folders),
    Set {
        file: PathBuf,
    },
    Run,
    Next,
    Previous,
    Pause,
    Resume,
    Status,
    /// Start a new cycle: images already shown can appear again.
    NewCycle,
    Config {
        #[command(subcommand)]
        command: ConfigCommand,
    },
    /// Simulate combined wallpapers for the collection and describe them,
    /// to compare layout settings. Nothing is shown or changed.
    CollageReport(CollageReport),
}
#[derive(Args)]
struct CollageReport {
    /// How many wallpaper changes to simulate.
    #[arg(long, default_value_t = 1000)]
    runs: usize,
    /// Layout to simulate (auto, justified, grid, adaptive, row); the
    /// configured one by default.
    #[arg(long)]
    layout: Option<String>,
    /// Monitor size as WIDTHxHEIGHT; the primary monitor by default.
    #[arg(long)]
    size: Option<String>,
    /// Shuffle seed; the same seed gives the same report.
    #[arg(long, default_value_t = 1)]
    seed: u64,
}
#[derive(Subcommand)]
enum ConfigCommand {
    Show,
}
#[derive(Args)]
struct Folders {
    #[arg(required = true)]
    folders: Vec<PathBuf>,
    #[arg(long, conflicts_with = "no_recursive")]
    recursive: bool,
    #[arg(long, conflicts_with = "recursive")]
    no_recursive: bool,
}
fn run() -> Result<(), Box<dyn std::error::Error>> {
    match Cli::parse().command {
        Command::Scan(args) => {
            for path in scanner::scan(&args.folders, !args.no_recursive)? {
                println!("{}", path.display());
            }
        }
        Command::Random(args) => {
            let images = scanner::scan(&args.folders, !args.no_recursive)?;
            let image = random_image(&images)?;
            SystemWallpaper.set_wallpaper(image)?;
            println!("{}", image.display());
        }
        Command::Set { file } => SystemWallpaper.set_wallpaper(&file)?,
        Command::Config {
            command: ConfigCommand::Show,
        } => {
            let config = Config::load(&Config::default_path()?)?;
            println!("{}", serde_json::to_string_pretty(&config)?);
        }
        Command::Run => run_slideshow()?,
        Command::CollageReport(args) => collage_report(args)?,
        command => {
            let control = match command {
                Command::Next => Control::Next,
                Command::Previous => Control::Previous,
                Command::Pause => Control::Pause,
                Command::Resume => Control::Resume,
                Command::Status => Control::Status,
                Command::NewCycle => Control::NewCycle,
                _ => unreachable!(),
            };
            let response = ipc::send(control)?;
            if !response.ok {
                return Err(response.message.into());
            }
            println!("{}", response.message);
        }
    }
    Ok(())
}

fn collage_report(args: CollageReport) -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::load(&Config::default_path()?)?;
    let mut settings = config.collage;
    if let Some(layout) = args.layout {
        settings.layout =
            serde_json::from_value(serde_json::Value::String(match layout.as_str() {
                "justified" => "mosaic".to_owned(),
                other => other.to_owned(),
            }))
            .map_err(|_| {
                format!("unknown layout {layout}; use auto, justified, grid, adaptive, or row")
            })?;
    }
    let target = match args.size {
        Some(size) => {
            let (width, height) = size
                .split_once(['x', 'X'])
                .and_then(|(w, h)| {
                    Some((w.trim().parse::<u32>().ok()?, h.trim().parse::<u32>().ok()?))
                })
                .filter(|(w, h)| *w > 0 && *h > 0)
                .ok_or("use --size WIDTHxHEIGHT, such as 1920x1080")?;
            (width, height)
        }
        None => mindswall_core::wallpaper::list_monitors()
            .ok()
            .and_then(|monitors| {
                let monitor = monitors.iter().find(|m| m.primary).or(monitors.first())?;
                Some((
                    u32::try_from(monitor.width).ok()?,
                    u32::try_from(monitor.height).ok()?,
                ))
            })
            .unwrap_or((1920, 1080)),
    };
    let images = config.images()?;
    eprintln!("Reading the sizes of {} images…", images.len());
    let sizes: Vec<(u32, u32)> = images
        .iter()
        .filter_map(|path| mindswall_core::utilities::dimensions(path).ok())
        .filter(|(width, height)| *width > 0 && *height > 0)
        .collect();
    let portrait = sizes.iter().filter(|(w, h)| h > w).count();
    println!(
        "Layout {:?}, gap {} px, grid gap {} px; {} portrait and {} landscape or square images",
        settings.layout,
        settings.gap,
        settings.grid_gap,
        portrait,
        sizes.len() - portrait
    );
    let report =
        mindswall_core::collage::report::simulate(&sizes, target, settings, args.runs, args.seed);
    print!("{report}");
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}
