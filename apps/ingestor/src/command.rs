/// What the ingestor should do in this run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Migrate,
    Ingest,
    /// Record today's (or `Snapshot:Date`'s) public prices.
    Snapshot,
    /// Record the hourly temperature forecast along every segment.
    Weather,
    All,
    ApiKey(ApiKeyCommand),
}

/// `api-key create <name> [plan]`, `api-key list`, `api-key revoke <prefix>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiKeyCommand {
    Create { name: String, plan: String },
    List,
    Revoke { prefix: String },
}

/// Plan given to new clients when none is named; must exist in the API's `ApiAccess:Plans`.
pub const DEFAULT_PLAN: &str = "trial";

const USAGE: &str = "usage: ingestor [migrate|ingest|snapshot|weather|all] | \
    ingestor api-key create <name> [plan] | api-key list | api-key revoke <prefix>";

/// Split positional arguments (the command) from `--Key=value` configuration args.
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<(Command, Vec<String>), String> {
    let (config_args, positional): (Vec<String>, Vec<String>) =
        args.into_iter().partition(|arg| arg.starts_with("--"));
    let words: Vec<&str> = positional.iter().map(String::as_str).collect();

    let command = match words.as_slice() {
        [] | ["all"] => Command::All,
        ["migrate"] => Command::Migrate,
        ["ingest"] => Command::Ingest,
        ["snapshot"] => Command::Snapshot,
        ["weather"] => Command::Weather,
        ["api-key", rest @ ..] => Command::ApiKey(parse_api_key(rest)?),
        [other, ..] => return Err(format!("unknown command '{other}'\n{USAGE}")),
    };
    Ok((command, config_args))
}

fn parse_api_key(words: &[&str]) -> Result<ApiKeyCommand, String> {
    match words {
        ["create", name] => create(name, DEFAULT_PLAN),
        ["create", name, plan] => create(name, plan),
        ["list"] => Ok(ApiKeyCommand::List),
        ["revoke", prefix] => Ok(ApiKeyCommand::Revoke {
            prefix: prefix.to_string(),
        }),
        _ => Err(USAGE.to_string()),
    }
}

fn create(name: &str, plan: &str) -> Result<ApiKeyCommand, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("api-key create: name must not be empty".to_string());
    }
    if plan.is_empty()
        || !plan
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    {
        return Err(format!(
            "api-key create: plan '{plan}' must be a lowercase slug"
        ));
    }
    Ok(ApiKeyCommand::Create {
        name: name.to_string(),
        plan: plan.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn defaults_to_all() {
        assert_eq!(parse(args(&[])).unwrap().0, Command::All);
    }

    #[test]
    fn keeps_configuration_args() {
        let (command, rest) = parse(args(&["--Database:MaxConnections=2", "migrate"])).unwrap();
        assert_eq!(command, Command::Migrate);
        assert_eq!(rest, args(&["--Database:MaxConnections=2"]));
    }

    #[test]
    fn parses_snapshot_with_backfill_args() {
        let (command, rest) = parse(args(&["snapshot", "--Snapshot:Days=7"])).unwrap();
        assert_eq!(command, Command::Snapshot);
        assert_eq!(rest, args(&["--Snapshot:Days=7"]));
    }

    #[test]
    fn parses_api_key_commands() {
        assert_eq!(
            parse(args(&["api-key", "create", "Petani Platform"]))
                .unwrap()
                .0,
            Command::ApiKey(ApiKeyCommand::Create {
                name: "Petani Platform".to_string(),
                plan: DEFAULT_PLAN.to_string()
            })
        );
        assert_eq!(
            parse(args(&["api-key", "create", "Acme", "partner"]))
                .unwrap()
                .0,
            Command::ApiKey(ApiKeyCommand::Create {
                name: "Acme".to_string(),
                plan: "partner".to_string()
            })
        );
        assert_eq!(
            parse(args(&["api-key", "revoke", "0123456789ab"]))
                .unwrap()
                .0,
            Command::ApiKey(ApiKeyCommand::Revoke {
                prefix: "0123456789ab".to_string()
            })
        );
        assert!(parse(args(&["api-key", "create", "Acme", "Gold Plan"])).is_err());
        assert!(parse(args(&["api-key"])).is_err());
    }

    #[test]
    fn rejects_unknown_command() {
        assert!(parse(args(&["seed"])).is_err());
    }
}
