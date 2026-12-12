use std::process::ExitCode;

use aura_windows::{IpcCommand, send_ipc_command};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = parse_args(&args) else {
        print_usage();
        return ExitCode::from(2);
    };

    match send_ipc_command(&cmd) {
        Ok(resp) => {
            println!("{}", resp.message);
            if resp.ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn parse_args(args: &[String]) -> Option<IpcCommand> {
    let first = args.first()?.as_str();
    match first {
        "ping" => Some(IpcCommand::Ping),
        "toggle-island" => Some(IpcCommand::ToggleIsland),
        "open-settings" => Some(IpcCommand::OpenSettings),
        "quit" => Some(IpcCommand::Quit),
        "notify" => {
            let title = args.get(1)?.clone();
            let mut body_parts = Vec::new();
            let mut urgent = false;
            for arg in args.iter().skip(2) {
                if arg == "--urgent" {
                    urgent = true;
                } else {
                    body_parts.push(arg.as_str());
                }
            }
            Some(IpcCommand::Notify {
                title,
                body: body_parts.join(" "),
                urgent,
            })
        }
        _ => None,
    }
}

fn print_usage() {
    eprintln!("Usage: aura-ctl <command>");
    eprintln!("  ping");
    eprintln!("  notify <title> [body...] [--urgent]");
    eprintln!("  toggle-island");
    eprintln!("  open-settings");
    eprintln!("  quit");
}


#[cfg(test)]
mod full_coverage_tests {
    use super::*;

    #[test]
    fn ut20_aura_ctl_parse_args_handles_all_valid_and_invalid_commands() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(parse_args(&s(&["ping"])), Some(IpcCommand::Ping));
        assert_eq!(parse_args(&s(&["toggle-island"])), Some(IpcCommand::ToggleIsland));
        assert_eq!(parse_args(&s(&["open-settings"])), Some(IpcCommand::OpenSettings));
        assert_eq!(parse_args(&s(&["quit"])), Some(IpcCommand::Quit));
        assert_eq!(
            parse_args(&s(&["notify", "Hi", "body", "--urgent"])),
            Some(IpcCommand::Notify { title: "Hi".into(), body: "body".into(), urgent: true })
        );
        assert_eq!(parse_args(&s(&["unknown"])), None);
        assert_eq!(parse_args(&s(&[])), None);
    }
}
