use serde::Serialize;
use std::{
    collections::BTreeMap,
    ffi::OsString,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::ExitCode,
    str::FromStr,
};
use writwell_contract::{
    CompiledContract, ContractPolicy, Decision, MAX_CONTRACT_BYTES, SessionError, SessionSnapshot,
    ValidationError, Verdict, compile, evaluate,
};
use writwell_core::{
    Classification, ContractDigest, DataFlow, Request, Selector, SessionId, Timestamp,
};

const HELP: &str = "Compile or evaluate a local Agent Execution Contract.

Usage:
  writwell contract validate <file> [--json]
  writwell contract inspect <file> [--json]
  writwell contract digest <file> [--json]
  writwell contract evaluate <file> --server ID --tool ID --action ID --resource LABEL
      --session ID --request ID --classification LEVEL --at UNIX_SECONDS
      [--created-at UNIX_SECONDS] [--destination ID] [--json]

LEVEL is public, internal, confidential or restricted.
--destination marks a transfer to a registered destination.
--created-at defaults to --at. Evaluation uses the initial session snapshot.
Evaluation makes a policy decision without reserving budget or dispatching tools.

Exit codes: 0 success or allow, 1 I/O error, 2 usage or request input error,
            3 invalid contract, 4 deny, 5 approval required.";

pub(crate) fn run(args: Vec<OsString>) -> io::Result<ExitCode> {
    let mut args = args.into_iter();
    let command = args.next();
    let args: Vec<_> = args.collect();
    if matches!(
        command.as_deref().and_then(|value| value.to_str()),
        Some("-h" | "--help")
    ) && args.is_empty()
    {
        writeln!(io::stdout().lock(), "{HELP}")?;
        return Ok(ExitCode::SUCCESS);
    }

    let json = args.iter().any(|arg| arg == "--json");
    let result = Command::parse(command)
        .and_then(|command| Invocation::parse(command, args))
        .and_then(Invocation::execute);
    match result {
        Ok(output) => output.write(io::stdout().lock(), json),
        Err(error) => {
            let mut stderr = io::stderr().lock();
            if json {
                write_json(&mut stderr, &ErrorOutput { error: &error }, false)?;
            } else {
                writeln!(stderr, "writwell contract: {}", error.message())?;
                if matches!(error, CommandError::Usage { .. }) {
                    writeln!(stderr, "See writwell contract --help.")?;
                }
            }
            Ok(ExitCode::from(error.exit_code()))
        }
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Command {
    Validate,
    Inspect,
    Digest,
    Evaluate,
}

impl Command {
    fn parse(value: Option<OsString>) -> Result<Self, CommandError> {
        match value.as_deref().and_then(|value| value.to_str()) {
            Some("validate") => Ok(Self::Validate),
            Some("inspect") => Ok(Self::Inspect),
            Some("digest") => Ok(Self::Digest),
            Some("evaluate") => Ok(Self::Evaluate),
            _ => Err(CommandError::usage(
                "expected validate, inspect, digest or evaluate",
            )),
        }
    }
}

struct Invocation {
    command: Command,
    path: PathBuf,
    options: BTreeMap<String, String>,
}

impl Invocation {
    fn parse(command: Command, args: Vec<OsString>) -> Result<Self, CommandError> {
        let mut path = None;
        let mut options = BTreeMap::new();
        let mut args = args.into_iter();
        let mut json = false;
        while let Some(arg) = args.next() {
            if arg == "--json" {
                if std::mem::replace(&mut json, true) {
                    return Err(CommandError::usage("duplicate --json option"));
                }
            } else if let Some(flag) = arg.to_str().filter(|value| value.starts_with('-')) {
                if command != Command::Evaluate
                    || !matches!(
                        flag,
                        "--server"
                            | "--tool"
                            | "--action"
                            | "--resource"
                            | "--session"
                            | "--request"
                            | "--classification"
                            | "--at"
                            | "--created-at"
                            | "--destination"
                    )
                {
                    return Err(CommandError::usage(format!("unknown option {flag:?}")));
                }
                let value = args
                    .next()
                    .and_then(|value| value.into_string().ok())
                    .filter(|value| !value.starts_with("--"))
                    .ok_or_else(|| {
                        CommandError::usage(format!("expected a UTF-8 value for {flag}"))
                    })?;
                if options.insert(flag.to_owned(), value).is_some() {
                    return Err(CommandError::usage(format!("duplicate {flag} option")));
                }
            } else if path.replace(PathBuf::from(arg)).is_some() {
                return Err(CommandError::usage("expected one contract file"));
            }
        }
        Ok(Self {
            command,
            path: path.ok_or_else(|| CommandError::usage("expected a contract file"))?,
            options,
        })
    }

    fn execute(self) -> Result<Output, CommandError> {
        let contract = load(&self.path)?;
        match self.command {
            Command::Validate => Ok(Output::Validated(contract.digest())),
            Command::Inspect => Ok(Output::Inspected(Box::new(contract))),
            Command::Digest => Ok(Output::Digest(contract.digest())),
            Command::Evaluate => {
                let evaluation = Evaluation::parse(&self.options)?;
                let state =
                    SessionSnapshot::initial(&contract, evaluation.session, evaluation.created_at)
                        .map_err(|error| CommandError::Session {
                            code: error,
                            message: error.to_string(),
                        })?;
                let decision = evaluate(&contract, &state, &evaluation.request, evaluation.at);
                Ok(Output::Evaluated(Box::new(EvaluationOutput {
                    contract_digest: contract.digest(),
                    state,
                    evaluated_at: evaluation.at,
                    decision,
                    dispatched: false,
                })))
            }
        }
    }
}

struct Evaluation {
    session: SessionId,
    request: Request,
    created_at: Timestamp,
    at: Timestamp,
}

impl Evaluation {
    fn parse(options: &BTreeMap<String, String>) -> Result<Self, CommandError> {
        let at = parse_time(required(options, "--at")?, "--at")?;
        let created_at = options
            .get("--created-at")
            .map_or(Ok(at), |value| parse_time(value, "--created-at"))?;
        let classification: Classification = parse_value(options, "--classification")?;
        let flow = match options.get("--destination") {
            Some(value) => DataFlow::Transfer {
                classification,
                destination: value
                    .parse()
                    .map_err(|_| CommandError::usage("invalid --destination value"))?,
            },
            None => DataFlow::Local { classification },
        };
        Ok(Self {
            session: parse_value(options, "--session")?,
            request: Request {
                id: parse_value(options, "--request")?,
                selector: Selector {
                    server: parse_value(options, "--server")?,
                    tool: parse_value(options, "--tool")?,
                    action: parse_value(options, "--action")?,
                    resource: parse_value(options, "--resource")?,
                },
                flow,
            },
            created_at,
            at,
        })
    }
}

fn required<'a>(
    options: &'a BTreeMap<String, String>,
    flag: &str,
) -> Result<&'a str, CommandError> {
    options
        .get(flag)
        .map(String::as_str)
        .ok_or_else(|| CommandError::usage(format!("missing {flag}")))
}

fn parse_value<T: FromStr>(
    options: &BTreeMap<String, String>,
    flag: &str,
) -> Result<T, CommandError> {
    required(options, flag)?
        .parse()
        .map_err(|_| CommandError::usage(format!("invalid {flag} value")))
}

fn parse_time(value: &str, flag: &str) -> Result<Timestamp, CommandError> {
    if !value.is_empty()
        && value.bytes().all(|byte| byte.is_ascii_digit())
        && let Ok(seconds) = value.parse()
    {
        return Ok(Timestamp(seconds));
    }
    Err(CommandError::usage(format!(
        "{flag} must be unsigned Unix seconds"
    )))
}

fn load(path: &Path) -> Result<CompiledContract, CommandError> {
    if !fs::metadata(path).map_err(CommandError::io)?.is_file() {
        return Err(CommandError::InputIo {
            message: "expected a regular contract file".to_owned(),
        });
    }
    let mut input = Vec::new();
    File::open(path)
        .and_then(|file| {
            file.take(MAX_CONTRACT_BYTES as u64 + 1)
                .read_to_end(&mut input)
        })
        .map_err(CommandError::io)?;
    compile(&input).map_err(|error| CommandError::InvalidContract { error })
}

enum Output {
    Validated(ContractDigest),
    Inspected(Box<CompiledContract>),
    Digest(ContractDigest),
    Evaluated(Box<EvaluationOutput>),
}

impl Output {
    fn write(&self, mut stdout: impl Write, json: bool) -> io::Result<ExitCode> {
        match self {
            Self::Validated(digest) if json => write_json(
                &mut stdout,
                &ValidationOutput {
                    valid: true,
                    digest: *digest,
                },
                false,
            )?,
            Self::Validated(digest) => {
                writeln!(stdout, "Valid Agent Execution Contract\nSHA-256 {digest}")?
            }
            Self::Inspected(contract) if json => write_json(
                &mut stdout,
                &InspectionOutput {
                    digest: contract.digest(),
                    policy: contract.policy(),
                },
                false,
            )?,
            Self::Inspected(contract) => {
                writeln!(stdout, "SHA-256 {}", contract.digest())?;
                write_json(&mut stdout, contract.policy(), true)?;
            }
            Self::Digest(digest) if json => {
                write_json(&mut stdout, &DigestOutput { digest: *digest }, false)?
            }
            Self::Digest(digest) => writeln!(stdout, "{digest}")?,
            Self::Evaluated(output) => {
                if json {
                    write_json(&mut stdout, output, false)?;
                } else {
                    let decision = &output.decision;
                    writeln!(
                        stdout,
                        "Verdict {:?} ({:?})\nEvaluation only. No upstream dispatch.",
                        decision.verdict(),
                        decision.reason()
                    )?;
                    if let Some(challenge) = decision.challenge() {
                        writeln!(stdout, "Approval challenge")?;
                        write_json(&mut stdout, challenge, true)?;
                    }
                }
                let code = match output.decision.verdict() {
                    Verdict::Allow => 0,
                    Verdict::Deny => 4,
                    Verdict::ApprovalRequired => 5,
                };
                return Ok(ExitCode::from(code));
            }
        }
        Ok(ExitCode::SUCCESS)
    }
}

#[derive(Serialize)]
struct ValidationOutput {
    valid: bool,
    digest: ContractDigest,
}

#[derive(Serialize)]
struct InspectionOutput<'a> {
    digest: ContractDigest,
    policy: &'a ContractPolicy,
}

#[derive(Serialize)]
struct DigestOutput {
    digest: ContractDigest,
}

#[derive(Serialize)]
struct EvaluationOutput {
    contract_digest: ContractDigest,
    state: SessionSnapshot,
    evaluated_at: Timestamp,
    #[serde(flatten)]
    decision: Decision,
    dispatched: bool,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum CommandError {
    Usage {
        message: String,
    },
    InputIo {
        message: String,
    },
    InvalidContract {
        #[serde(flatten)]
        error: ValidationError,
    },
    Session {
        code: SessionError,
        message: String,
    },
}

impl CommandError {
    fn usage(message: impl Into<String>) -> Self {
        Self::Usage {
            message: message.into(),
        }
    }

    fn io(error: io::Error) -> Self {
        Self::InputIo {
            message: error.to_string(),
        }
    }

    fn message(&self) -> String {
        match self {
            Self::Usage { message } | Self::InputIo { message } | Self::Session { message, .. } => {
                message.clone()
            }
            Self::InvalidContract { error } => error.to_string(),
        }
    }

    fn exit_code(&self) -> u8 {
        match self {
            Self::InputIo { .. } => 1,
            Self::Usage { .. } | Self::Session { .. } => 2,
            Self::InvalidContract { .. } => 3,
        }
    }
}

#[derive(Serialize)]
struct ErrorOutput<'a> {
    error: &'a CommandError,
}

fn write_json(mut output: impl Write, value: &impl Serialize, pretty: bool) -> io::Result<()> {
    if pretty {
        serde_json::to_writer_pretty(&mut output, value)
    } else {
        serde_json::to_writer(&mut output, value)
    }
    .map_err(io::Error::other)?;
    writeln!(output)
}
