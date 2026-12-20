#![cfg_attr(not(test), deny(clippy::unwrap_used))]

use std::{io::Write, path::PathBuf};

use clap::{Parser, Subcommand};
use miette::IntoDiagnostic;

#[derive(Parser, Debug)]
#[command(version, about = "Build and serve a Heine static site")]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
    /// Only render pages newer than their page definition and content files.
    #[arg(long, global = true)]
    quick: bool,

    /// Replace a non-empty output directory that Heine does not yet manage.
    #[arg(long, global = true, conflicts_with = "quick")]
    clean_output: bool,

    /// Permit selected renderer profiles to start configured external programs.
    #[arg(long, global = true)]
    allow_external_renderers: bool,

    /// Ignore renderer-cache hits and refresh selected renderer results.
    #[arg(long, global = true)]
    refresh_renderers: bool,

    /// Site root; defaults to the nearest ancestor with heine.toml, content/, and templates/.
    #[arg(long, global = true)]
    root: Option<PathBuf>,

    /// Include draft pages in the local preview.
    #[arg(long, global = true)]
    drafts: bool,

    /// IP address for the development server; defaults to the local machine only.
    #[arg(long, global = true)]
    host: Option<std::net::IpAddr>,

    /// First unprivileged server port to try; defaults to 1111.
    #[arg(long, global = true, value_parser = port)]
    port: Option<u16>,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Create a new site in a directory that does not exist yet.
    New {
        /// New site directory; its parent must exist.
        path: PathBuf,
    },
    /// Build, serve, and live-reload a site for local development.
    Serve,
}

fn port(value: &str) -> Result<u16, String> {
    let port = value.parse::<u16>().map_err(|error| error.to_string())?;
    if port < 1024 {
        return Err("port must be between 1024 and 65535".into());
    }
    Ok(port)
}

fn main() -> miette::Result<()> {
    let cli = Cli::parse();
    if let Some(Command::New { path }) = &cli.command {
        if cli.root.is_some()
            || cli.quick
            || cli.clean_output
            || cli.allow_external_renderers
            || cli.refresh_renderers
            || cli.drafts
            || cli.host.is_some()
            || cli.port.is_some()
        {
            return Err(miette::miette!(
                "build and serve options do not apply to `heine new`"
            ));
        }
        heine::create_new_site(path).into_diagnostic()?;
        writeln!(
            std::io::stdout(),
            "Created site:\n{}\nChange to that directory and run `heine serve`.",
            path.display()
        )
        .into_diagnostic()?;
        return Ok(());
    }
    if matches!(cli.command, Some(Command::Serve)) && cli.quick {
        return Err(miette::miette!(
            "--quick applies to builds, not `heine serve`"
        ));
    }
    if cli.command.is_none() && (cli.drafts || cli.host.is_some() || cli.port.is_some()) {
        return Err(miette::miette!(
            "--drafts, --host, and --port apply to `heine serve`"
        ));
    }
    let cwd = std::env::current_dir().into_diagnostic()?;
    let root = match cli.root.or_else(|| heine::find_site_root(&cwd)) {
        Some(root) => root,
        None => {
            return Err(miette::miette!(
                "could not find a site root containing heine.toml, content/, and templates/"
            ));
        }
    };
    if let Some(Command::Serve) = cli.command {
        let defaults = heine::ServeOptions::default();
        let options = heine::ServeOptions::with_host(
            cli.host.unwrap_or_else(|| defaults.host()),
            cli.port.unwrap_or_else(|| defaults.port()),
        )
        .map_err(miette::Report::new)?;
        let options = if cli.clean_output {
            options.clean_output()
        } else {
            options
        };
        let options = if cli.drafts {
            options.with_drafts()
        } else {
            options
        };
        let options = if cli.allow_external_renderers {
            options.allow_external_renderers()
        } else {
            options
        };
        let options = if cli.refresh_renderers {
            options.refresh_renderers()
        } else {
            options
        };
        return heine::serve_at(&root, options);
    }
    let mode = if cli.quick {
        heine::BuildMode::Quick
    } else {
        heine::BuildMode::Full
    };
    let options = if cli.clean_output {
        heine::BuildOptions::new(mode).clean_output()
    } else {
        heine::BuildOptions::new(mode)
    };
    let options = if cli.allow_external_renderers {
        options.allow_external_renderers()
    } else {
        options
    };
    let options = if cli.refresh_renderers {
        options.refresh_renderers()
    } else {
        options
    };
    heine::build_at_with_options(&root, options)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renderer_flags_parse_for_builds() {
        let cli =
            Cli::try_parse_from(["heine", "--allow-external-renderers", "--refresh-renderers"])
                .expect("renderer build options parse");

        assert!(cli.allow_external_renderers);
        assert!(cli.refresh_renderers);
    }

    #[test]
    fn renderer_flags_parse_for_the_development_server() {
        let cli = Cli::try_parse_from([
            "heine",
            "serve",
            "--allow-external-renderers",
            "--refresh-renderers",
        ])
        .expect("renderer server options parse");
        let Some(Command::Serve) = cli.command else {
            panic!("expected serve command");
        };

        assert!(cli.allow_external_renderers);
        assert!(cli.refresh_renderers);
    }

    #[test]
    fn serve_options_have_the_same_values_on_either_side_of_the_command() {
        let before = Cli::try_parse_from([
            "heine",
            "--root",
            "site",
            "--clean-output",
            "--allow-external-renderers",
            "--refresh-renderers",
            "--drafts",
            "--host",
            "127.0.0.1",
            "--port",
            "1234",
            "serve",
        ])
        .unwrap();
        let after = Cli::try_parse_from([
            "heine",
            "serve",
            "--root",
            "site",
            "--clean-output",
            "--allow-external-renderers",
            "--refresh-renderers",
            "--drafts",
            "--host",
            "127.0.0.1",
            "--port",
            "1234",
        ])
        .unwrap();
        assert_eq!(before.root, after.root);
        assert_eq!(before.clean_output, after.clean_output);
        assert_eq!(
            before.allow_external_renderers,
            after.allow_external_renderers
        );
        assert_eq!(before.refresh_renderers, after.refresh_renderers);
        assert_eq!(before.drafts, after.drafts);
        assert_eq!(before.host, after.host);
        assert_eq!(before.port, after.port);
        assert_eq!(before.root, Some(PathBuf::from("site")));
        assert!(
            before.clean_output
                && before.allow_external_renderers
                && before.refresh_renderers
                && before.drafts
        );
        assert_eq!(
            before.host,
            Some(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST))
        );
        assert_eq!(before.port, Some(1234));
    }

    #[test]
    fn subcommand_value_takes_precedence_for_repeated_global_options() {
        let cli =
            Cli::try_parse_from(["heine", "--root", "one", "serve", "--root", "two"]).unwrap();
        assert_eq!(cli.root, Some(PathBuf::from("two")));
    }
}
