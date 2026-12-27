//! Command-line flags for the warm overlay and its short-lived forwarder.
//!
//! A no-argument invocation starts the warm overlay. Every existing action flag
//! is a single forwardable command; unknown flags are rejected explicitly rather
//! than silently starting a second warm instance.

use std::fmt;

/// One action a shortcut or launcher can request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flag {
    PriceCheck,
    Hide,
    Regex,
    Runes,
    CraftCheck,
    ReadTab,
}

impl Flag {
    pub const ALL: [Flag; 6] = [
        Flag::PriceCheck,
        Flag::Hide,
        Flag::Regex,
        Flag::Runes,
        Flag::CraftCheck,
        Flag::ReadTab,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Flag::PriceCheck => "--price-check",
            Flag::Hide => "--hide",
            Flag::Regex => "--regex",
            Flag::Runes => "--runes",
            Flag::CraftCheck => "--craft-check",
            Flag::ReadTab => "--read-tab",
        }
    }
}

impl fmt::Display for Flag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What an invocation asks the binary to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cli {
    /// No flag: start the warm overlay instance.
    Run,
    /// Forward one action to the warm instance and exit.
    Action(Flag),
}

/// Why an invocation cannot be handled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliError {
    UnknownFlag(String),
    MultipleActions(Vec<String>),
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CliError::UnknownFlag(arg) => write!(f, "unknown argument `{arg}`"),
            CliError::MultipleActions(args) => {
                write!(f, "expected one action flag, got {}", args.join(" "))
            }
        }
    }
}

impl std::error::Error for CliError {}

/// Parse the arguments after argv[0].
pub fn parse_args<I, S>(args: I) -> Result<Cli, CliError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut actions: Vec<(String, Flag)> = Vec::new();
    for arg in args {
        let arg = arg.as_ref();
        let flag = match arg {
            "--price-check" => Flag::PriceCheck,
            "--hide" => Flag::Hide,
            "--regex" => Flag::Regex,
            "--runes" => Flag::Runes,
            "--craft-check" => Flag::CraftCheck,
            "--read-tab" => Flag::ReadTab,
            other => return Err(CliError::UnknownFlag(other.to_string())),
        };
        actions.push((arg.to_string(), flag));
    }
    match actions.len() {
        0 => Ok(Cli::Run),
        1 => Ok(Cli::Action(actions[0].1)),
        _ => Err(CliError::MultipleActions(
            actions.into_iter().map(|(a, _)| a).collect(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_arguments_starts_the_warm_instance() {
        assert_eq!(parse_args(Vec::<&str>::new()).unwrap(), Cli::Run);
    }

    #[test]
    fn every_existing_flag_is_accepted() {
        let cases = [
            ("--price-check", Flag::PriceCheck),
            ("--hide", Flag::Hide),
            ("--regex", Flag::Regex),
            ("--runes", Flag::Runes),
            ("--craft-check", Flag::CraftCheck),
            ("--read-tab", Flag::ReadTab),
        ];
        for (arg, flag) in cases {
            assert_eq!(parse_args([arg]).unwrap(), Cli::Action(flag));
            assert_eq!(flag.as_str(), arg);
        }
    }

    #[test]
    fn unknown_flags_are_rejected_explicitly() {
        assert_eq!(
            parse_args(["--bogus"]).unwrap_err(),
            CliError::UnknownFlag("--bogus".into())
        );
        assert_eq!(
            parse_args(["positional"]).unwrap_err(),
            CliError::UnknownFlag("positional".into())
        );
    }

    #[test]
    fn multiple_action_flags_are_rejected() {
        assert_eq!(
            parse_args(["--price-check", "--hide"]).unwrap_err(),
            CliError::MultipleActions(vec!["--price-check".into(), "--hide".into()])
        );
    }
}
