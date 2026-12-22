//! `api-key` commands: issue, list and revoke data-API keys.

use rustnx::hosting::ServiceProvider;
use store::ApiClientRepository;

use crate::command::ApiKeyCommand;

type BoxError = Box<dyn std::error::Error>;

pub async fn run(scope: &ServiceProvider, command: &ApiKeyCommand) -> Result<(), BoxError> {
    let clients = scope.get::<ApiClientRepository>()?;
    match command {
        ApiKeyCommand::Create { name, plan } => {
            let (client, key) = clients.create(name, plan).await?;
            println!(
                "api-key: created client {} \"{}\" (plan {})",
                client.id, client.name, client.plan
            );
            println!("api-key: prefix {}", client.key_prefix);
            println!("api-key: key, shown once; give it to the client now:");
            println!("{}", key.plaintext);
        }
        ApiKeyCommand::List => {
            let all = clients.list().await?;
            if all.is_empty() {
                println!("api-key: no clients");
            }
            for client in all {
                let status = client.revoked_at.map_or_else(
                    || "active".to_string(),
                    |at| format!("revoked {}", at.format("%Y-%m-%d")),
                );
                println!(
                    "{}  {:<10} {:<9} {}  {}",
                    client.key_prefix,
                    client.plan,
                    status,
                    client.created_at.format("%Y-%m-%d"),
                    client.name
                );
            }
        }
        ApiKeyCommand::Revoke { prefix } => {
            if clients.revoke(prefix).await? {
                println!(
                    "api-key: revoked {prefix} (cached keys expire within ApiAccess:CacheSeconds)"
                );
            } else {
                return Err(format!("no active key with prefix '{prefix}'").into());
            }
        }
    }
    Ok(())
}
