//! Rantara HTTP API host.

mod access;
mod dto;
mod endpoints;
mod error;
mod services;
mod settings;
mod startup;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (app, address) = startup::build(std::env::args().skip(1))?;
    println!("rantara api listening on http://{address} (docs at /scalar)");
    app.run(address).await?;
    Ok(())
}
