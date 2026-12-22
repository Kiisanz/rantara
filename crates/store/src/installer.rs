use rustnx::data::{DataServiceCollectionExt, DbContext, DbContextOptions};
use rustnx::hosting::{OptionsServiceCollectionExt, ServiceCollection};

use crate::{
    ApiClientRepository, CommodityProfileRepository, MarketPriceRepository, NetworkRepository,
    PriceRepository, RawPayloadRepository, RouteConditionsRepository, SimulationRepository,
};

/// Configuration section bound to `DbContextOptions` (e.g. `Database:ConnectionString`,
/// or the `Database__ConnectionString` environment variable).
pub const DEFAULT_DATABASE_SECTION: &str = "Database";

/// Registers the database pool, the scoped `DbContext`, and every repository.
pub trait StoreServiceCollectionExt {
    fn add_store(&mut self, section: &str) -> &mut Self;
}

impl StoreServiceCollectionExt for ServiceCollection {
    fn add_store(&mut self, section: &str) -> &mut Self {
        let section_name = section.to_string();
        self.add_db_context_from_configuration::<DbContext>(section);
        self.add_options::<DbContextOptions<DbContext>>()
            .validate(move |options| {
                if options.connection_string.trim().is_empty() {
                    Err(format!(
                        "'{section_name}:ConnectionString' is not set; configure it in \
                         appsettings.{{Environment}}.json or the \
                         '{section_name}__ConnectionString' environment variable"
                    ))
                } else {
                    Ok(())
                }
            })
            .validate_on_start();

        self.add_scoped(|ctx| {
            Ok(CommodityProfileRepository::new(
                (*ctx.get::<DbContext>()?).clone(),
            ))
        })
        .add_scoped(|ctx| Ok(NetworkRepository::new((*ctx.get::<DbContext>()?).clone())))
        .add_scoped(|ctx| Ok(PriceRepository::new((*ctx.get::<DbContext>()?).clone())))
        .add_scoped(|ctx| {
            Ok(SimulationRepository::new(
                (*ctx.get::<DbContext>()?).clone(),
            ))
        })
        .add_scoped(|ctx| {
            Ok(RawPayloadRepository::new(
                (*ctx.get::<DbContext>()?).clone(),
            ))
        })
        .add_scoped(|ctx| Ok(ApiClientRepository::new((*ctx.get::<DbContext>()?).clone())))
        .add_scoped(|ctx| {
            Ok(MarketPriceRepository::new(
                (*ctx.get::<DbContext>()?).clone(),
            ))
        })
        .add_scoped(|ctx| {
            Ok(RouteConditionsRepository::new(
                (*ctx.get::<DbContext>()?).clone(),
            ))
        })
    }
}
