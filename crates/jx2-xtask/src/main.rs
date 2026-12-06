//! CLI entrypoint for `jx2-xtask` release packaging and client-install verification.

use std::path::PathBuf;
use std::process::ExitCode;

use jx2_xtask::{install_side_by_side, package_release, verify_client_install};

const USAGE: &str = "\
Usage:
  jx2-xtask package --target <triple> --bin-path <path> [--out-dir dist]
  jx2-xtask verify-install <client-dir>
  jx2-xtask install-side-by-side --target <triple> --bin-path <path> --client-dir <dir>";

#[derive(Debug, PartialEq, Eq)]
enum Command {
    Help,
    Package {
        target: String,
        bin_path: PathBuf,
        out_dir: PathBuf,
    },
    VerifyInstall {
        client_dir: PathBuf,
    },
    InstallSideBySide {
        target: String,
        bin_path: PathBuf,
        client_dir: PathBuf,
    },
}

fn parse_args<I>(args: I) -> Result<Command, String>
where
    I: IntoIterator<Item = String>,
{
    let mut iter = args.into_iter();
    let Some(subcommand) = iter.next() else {
        return Err("missing subcommand".to_string());
    };

    if matches!(subcommand.as_str(), "-h" | "--help" | "help") {
        return Ok(Command::Help);
    }

    match subcommand.as_str() {
        "package" => parse_package_args(iter),
        "verify-install" => parse_verify_args(iter),
        "install-side-by-side" => parse_install_args(iter),
        other => Err(format!("unknown subcommand '{other}'")),
    }
}

fn next_flag_value<I>(iter: &mut I, flag: &str) -> Result<String, String>
where
    I: Iterator<Item = String>,
{
    iter.next()
        .filter(|val| !val.starts_with("--"))
        .ok_or_else(|| format!("missing value for {flag}"))
}

fn parse_package_args<I>(mut iter: I) -> Result<Command, String>
where
    I: Iterator<Item = String>,
{
    let mut target: Option<String> = None;
    let mut bin_path: Option<PathBuf> = None;
    let mut out_dir = PathBuf::from("dist");

    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "-h" | "--help" => return Ok(Command::Help),
            "--target" => target = Some(next_flag_value(&mut iter, "--target")?),
            "--bin-path" => {
                bin_path = Some(PathBuf::from(next_flag_value(&mut iter, "--bin-path")?))
            }
            "--out-dir" => out_dir = PathBuf::from(next_flag_value(&mut iter, "--out-dir")?),
            other => return Err(format!("unknown or unexpected argument '{other}'")),
        }
    }

    let target = target.ok_or_else(|| "missing required flag --target".to_string())?;
    let bin_path = bin_path.ok_or_else(|| "missing required flag --bin-path".to_string())?;
    Ok(Command::Package {
        target,
        bin_path,
        out_dir,
    })
}

fn parse_verify_args<I>(mut iter: I) -> Result<Command, String>
where
    I: Iterator<Item = String>,
{
    let mut client_dir: Option<PathBuf> = None;

    for arg in &mut iter {
        match arg.as_str() {
            "-h" | "--help" => return Ok(Command::Help),
            other if other.starts_with('-') => {
                return Err(format!("unknown or unexpected flag '{other}'"));
            }
            other => {
                if client_dir.is_some() {
                    return Err(format!("unexpected extra argument '{other}'"));
                }
                client_dir = Some(PathBuf::from(other));
            }
        }
    }

    let client_dir = client_dir.ok_or_else(|| "missing required <client-dir>".to_string())?;
    Ok(Command::VerifyInstall { client_dir })
}

fn parse_install_args<I>(mut iter: I) -> Result<Command, String>
where
    I: Iterator<Item = String>,
{
    let mut target: Option<String> = None;
    let mut bin_path: Option<PathBuf> = None;
    let mut client_dir: Option<PathBuf> = None;

    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "-h" | "--help" => return Ok(Command::Help),
            "--target" => target = Some(next_flag_value(&mut iter, "--target")?),
            "--bin-path" => {
                bin_path = Some(PathBuf::from(next_flag_value(&mut iter, "--bin-path")?))
            }
            "--client-dir" => {
                client_dir = Some(PathBuf::from(next_flag_value(&mut iter, "--client-dir")?))
            }
            other => return Err(format!("unknown or unexpected argument '{other}'")),
        }
    }

    let target = target.ok_or_else(|| "missing required flag --target".to_string())?;
    let bin_path = bin_path.ok_or_else(|| "missing required flag --bin-path".to_string())?;
    let client_dir = client_dir.ok_or_else(|| "missing required flag --client-dir".to_string())?;
    Ok(Command::InstallSideBySide {
        target,
        bin_path,
        client_dir,
    })
}

fn run() -> Result<(), String> {
    match parse_args(std::env::args().skip(1))? {
        Command::Help => {
            println!("{USAGE}");
            Ok(())
        }
        Command::Package {
            target,
            bin_path,
            out_dir,
        } => {
            let report = package_release(&target, &bin_path, &out_dir)?;
            println!("out_dir: {}", report.out_dir.display());
            println!("staged_binary: {}", report.staged_binary.display());
            println!("binary_bytes: {}", report.binary_bytes);
            println!("binary_sha256: {}", report.binary_sha256);
            println!("checksums_path: {}", report.checksums_path.display());
            Ok(())
        }
        Command::VerifyInstall { client_dir } => {
            let report = verify_client_install(&client_dir)?;
            println!("package_ini_name: {}", report.package_ini_name);
            println!("package_count: {}", report.package_count);
            println!("package_names: {}", report.package_names.join(", "));
            Ok(())
        }
        Command::InstallSideBySide {
            target,
            bin_path,
            client_dir,
        } => {
            let dest_path = install_side_by_side(&bin_path, &client_dir, &target)?;
            println!("installed_binary: {}", dest_path.display());
            Ok(())
        }
    }
}

fn main() -> ExitCode {
    if let Err(err) = run() {
        eprintln!("error: {err}\n\n{USAGE}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_package_with_default_and_custom_out_dir() {
        let cmd = parse_args([
            "package".into(),
            "--target".into(),
            "x86_64-pc-windows-msvc".into(),
            "--bin-path".into(),
            "target/release/jx2-client.exe".into(),
        ])
        .expect("package args should parse");
        assert_eq!(
            cmd,
            Command::Package {
                target: "x86_64-pc-windows-msvc".into(),
                bin_path: PathBuf::from("target/release/jx2-client.exe"),
                out_dir: PathBuf::from("dist"),
            }
        );

        let custom = parse_args([
            "package".into(),
            "--target".into(),
            "x86_64-unknown-linux-gnu".into(),
            "--bin-path".into(),
            "jx2-client".into(),
            "--out-dir".into(),
            "target/dist_verify".into(),
        ])
        .expect("package args with out-dir should parse");
        assert_eq!(
            custom,
            Command::Package {
                target: "x86_64-unknown-linux-gnu".into(),
                bin_path: PathBuf::from("jx2-client"),
                out_dir: PathBuf::from("target/dist_verify"),
            }
        );
    }

    #[test]
    fn parses_verify_and_install_and_rejects_invalid_args() {
        let verify = parse_args(["verify-install".into(), "C:/Games/JX2".into()])
            .expect("verify-install should parse");
        assert_eq!(
            verify,
            Command::VerifyInstall {
                client_dir: PathBuf::from("C:/Games/JX2")
            }
        );

        let install = parse_args([
            "install-side-by-side".into(),
            "--target".into(),
            "x86_64-pc-windows-msvc".into(),
            "--bin-path".into(),
            "jx2-client.exe".into(),
            "--client-dir".into(),
            "C:/Games/JX2".into(),
        ])
        .expect("install-side-by-side should parse");
        assert_eq!(
            install,
            Command::InstallSideBySide {
                target: "x86_64-pc-windows-msvc".into(),
                bin_path: PathBuf::from("jx2-client.exe"),
                client_dir: PathBuf::from("C:/Games/JX2"),
            }
        );

        assert!(parse_args(Vec::<String>::new()).is_err());
        assert!(parse_args(["unknown".into()]).is_err());
        assert!(parse_args(["package".into(), "--target".into(), "t".into()]).is_err());
        assert!(parse_args(["verify-install".into()]).is_err());
        assert!(parse_args(["verify-install".into(), "--bad".into()]).is_err());
        assert!(parse_args(["install-side-by-side".into(), "--target".into()]).is_err());
    }
}
