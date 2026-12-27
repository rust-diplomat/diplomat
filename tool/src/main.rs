use clap::{Parser, Subcommand};
use std::path::PathBuf;

use diplomat_tool::config::Config;

#[derive(Debug, Subcommand)]
enum Commands {
    /// Generate binding files for a given backend.
    #[clap(name="gen")]
    Generate {
        /// The target language, "c", "cpp", "js", "demo_gen", "kotlin" (JVM), "dotnet" (C#), or "rust" (experimental)
        #[clap()]
        target_language: String,
        
        #[clap(short = 'u', long)]
        docs_base_urls: Vec<String>,
        
        /// What features (`#[diplomat::attr(feature=)]`) are supported.
        /// Backend-specific configs set elsewhere can override this.
        #[arg(long, value_parser, action=clap::ArgAction::Append)]
        features_enabled: Vec<String>,

        #[clap(short = 's', long)]
        silent: bool,
        
        /// The folder output for the bindings.
        #[clap(value_parser)]
        out_folder: PathBuf,

        /// The path to an optional config file to override code generation defaults.
        /// This is where [`config::Config`] is filled in.
        ///
        /// We assume by default that this is located in the root directory.
        #[clap(short, long, value_parser, default_value = "config.toml")]
        config_file: PathBuf,

        #[arg(long, value_parser, action=clap::ArgAction::Append)]
        config: Vec<String>,

        /// The path to the lib.rs file.
        #[clap(short, long, value_parser, default_value = "src/lib.rs")]
        entry: PathBuf,
    },
    /// Generate a serialized .diplomat_env file, to be used by gen for imports.
    #[clap(name="gen_env")]
    GenerateEnvironment {
        /// Pretty-print output
        #[clap(short, long)]
        pretty : bool,
        
        /// The file output for the environment file.
        #[clap(value_parser)]
        out_path: PathBuf,

        /// The path to an optional config file to override code generation defaults.
        /// This is where [`config::Config`] is filled in.
        ///
        /// We assume by default that this is located in the root directory.
        #[clap(short, long, value_parser, default_value = "config.toml")]
        config_file: PathBuf,

        #[arg(long, value_parser, action=clap::ArgAction::Append)]
        config: Vec<String>,

        /// The path to the lib.rs file.
        #[clap(short, long, value_parser, default_value = "src/lib.rs")]
        entry: PathBuf,
    }
}

/// diplomat-tool CLI options, as parsed by [clap-derive].
#[derive(Debug, Parser)]
#[clap(
    name = "diplomat-tool",
    about = "Generate bindings to a target language"
)]
struct Opt {
    #[command(subcommand)]
    command : Commands,
}

fn main() -> std::io::Result<()> {
    let opt = Opt::parse();

    match opt.command {
        Commands::GenerateEnvironment { pretty, config: config_vec, config_file, entry, out_path } => {
            // -- Config Parsing --

            // Read file:

            let path = config_file;

            let mut config = Config::default();
            config.read_file(&path).expect("Error loading config");

            // Read CLI:
            config.read_cli_settings(config_vec);

            // -- Config Parsing --
            diplomat_tool::gen_env(&entry, config.shared_config, &out_path, pretty)
        }
        Commands::Generate { config: config_vec, config_file, entry, out_folder, target_language, docs_base_urls, features_enabled, silent } => {
            // -- Config Parsing --

            // Read file:

            let path = config_file;

            let mut config = Config::default();
            config.read_file(&path).expect("Error loading config");

            // Read CLI:
            config.read_cli_settings(config_vec);

            // -- Config Parsing --
            config.shared_config.features_enabled = features_enabled.iter().cloned().collect();
            diplomat_tool::gen(
                &entry,
                &target_language,
                &out_folder,
                &diplomat_core::hir::DocsUrlGenerator::with_base_urls(
                    docs_base_urls
                        .iter()
                        .filter_map(|entry| entry.strip_prefix("*:").map(ToString::to_string))
                        .next(),
                    docs_base_urls
                        .iter()
                        .filter(|entry| !entry.starts_with('*'))
                        .map(|entry| {
                            let mut parts = entry.splitn(2, ':');
                            (
                                parts.next().unwrap().to_string(),
                                parts
                                    .next()
                                    .expect("Expected syntax <crate>|*:<url>")
                                    .to_string(),
                            )
                        })
                        .collect(),
                ),
                config,
                silent,
            )
        }
    }
}
