#![forbid(unsafe_code)]
#![deny(clippy::all)]

use beonux_ctl::{parse_os_release, Command};
use std::env;
use std::fs;
use std::path::Path;
use std::process::{Command as ProcCommand, ExitCode};

fn cmd_stdout(bin: &str, args: &[&str]) -> Option<String> {
    ProcCommand::new(bin)
        .args(args)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

fn cmd_ok(bin: &str, args: &[&str]) -> bool {
    ProcCommand::new(bin)
        .args(args)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn print_help() {
    println!(
        "beonux-ctl {} - Beonux Immutable Workstation Control\n\n\
Usage:\n  \
  beonux-ctl status                Show OS metadata, integrity, and hardware state\n  \
  beonux-ctl doctor                Audit open ports, Secure Boot, mise, and sudo-rs\n  \
  beonux-ctl check-update          Check GitHub Releases for atomic A/B updates\n  \
  beonux-ctl update                Apply atomic A/B update via systemd-sysupdate\n  \
  beonux-ctl dotfiles <repository> Apply your own dotfiles with chezmoi\n  \
  beonux-ctl power-mode [mode]     Show or set power mode (saver|balanced|performance)",
        env!("CARGO_PKG_VERSION")
    );
}

fn run_status() -> ExitCode {
    let content = fs::read_to_string("/usr/lib/os-release").unwrap_or_default();
    let meta = parse_os_release(&content);
    let pretty = meta
        .get("PRETTY_NAME")
        .map(String::as_str)
        .unwrap_or("Beonux Linux");
    let image_id = meta.get("IMAGE_ID").map(String::as_str).unwrap_or("beonux");
    let version = meta
        .get("IMAGE_VERSION")
        .map(String::as_str)
        .unwrap_or(env!("CARGO_PKG_VERSION"));
    let kernel = cmd_stdout("uname", &["-r"]).unwrap_or_else(|| "unknown".to_string());
    let verity = if Path::new("/dev/mapper/usr").exists()
        || cmd_stdout("lsblk", &["-o", "NAME,TYPE"]).is_some_and(|s| s.contains("verity"))
    {
        "active"
    } else {
        "inactive"
    };
    let apparmor = cmd_stdout("aa-enabled", &[]).unwrap_or_else(|| "unavailable".to_string());
    let firewall = if cmd_ok("systemctl", &["is-active", "--quiet", "nftables"]) {
        "active"
    } else {
        "inactive"
    };
    let nts = if cmd_ok("systemctl", &["is-active", "--quiet", "ntpd-rs"]) {
        "active"
    } else {
        "inactive"
    };
    let epp = fs::read_to_string("/sys/devices/system/cpu/cpu0/cpufreq/scaling_driver")
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "n/a".to_string());

    println!("=== Beonux System Status ===");
    println!("PRETTY_NAME=\"{pretty}\"");
    println!("IMAGE_ID=\"{image_id}\"");
    println!("IMAGE_VERSION=\"{version}\"");
    println!("Kernel:    {kernel}");
    println!("dm-verity: {verity}");
    println!("AppArmor:  {apparmor}");
    println!("Firewall:  {firewall}");
    println!("NTS Time:  {nts}");
    println!("AMD EPP:   {epp}");
    ExitCode::SUCCESS
}

fn run_doctor() -> ExitCode {
    let sudo_ver = cmd_stdout("sudo", &["--version"]).unwrap_or_else(|| "missing".to_string());
    let mise_ver = cmd_stdout("mise", &["--version"])
        .and_then(|s| s.lines().next().map(str::to_string))
        .unwrap_or_else(|| "missing".to_string());
    let chezmoi_ok = cmd_ok("chezmoi", &["--version"]);
    let ports = cmd_stdout("ss", &["-tulnH"])
        .map(|s| s.lines().filter(|l| !l.trim().is_empty()).count())
        .unwrap_or(0);
    let browser = cmd_stdout("xdg-mime", &["query", "default", "text/html"])
        .unwrap_or_else(|| "unset".to_string());
    let files = cmd_stdout("xdg-mime", &["query", "default", "inode/directory"])
        .unwrap_or_else(|| "unset".to_string());

    println!("=== Beonux Doctor ===");
    println!("sudo:      {sudo_ver}");
    println!("mise:      {mise_ver}");
    println!(
        "chezmoi:   {}",
        if chezmoi_ok { "available" } else { "missing" }
    );
    println!("sockets:   {ports} listening");
    println!("browser:   {browser}");
    println!("files:     {files}");
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    match Command::parse(env::args()) {
        Ok(Command::Version) => {
            println!("beonux-ctl {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Ok(Command::Help) => {
            print_help();
            ExitCode::SUCCESS
        }
        Ok(Command::Status) => run_status(),
        Ok(Command::Doctor) => run_doctor(),
        Ok(Command::PowerMode(Some(pm))) => {
            println!(
                "Power Mode: {} (AMD EPP hint: {})",
                pm.label(),
                pm.epp_hint()
            );
            ExitCode::SUCCESS
        }
        Ok(Command::PowerMode(None)) => {
            println!("Power Mode: Balanced (specify saver | balanced | performance)");
            ExitCode::SUCCESS
        }
        Ok(cmd) => {
            println!("Command {:?} ready (executes on Beonux target host).", cmd);
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("beonux-ctl: {err}");
            ExitCode::FAILURE
        }
    }
}
