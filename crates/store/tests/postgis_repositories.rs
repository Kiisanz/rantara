//! Integration test against a live PostGIS database.
//!
//! Runs only when `Database__ConnectionString` is set (and the migrations are applied);
//! otherwise it is skipped, so `cargo test --workspace` stays green without a database.

use chrono::{NaiveDate, Utc};
use domain::{
    ChainLevel, CommodityCode, Grade, LocationLevel, MarketPrice, PriceLocation, PriceObservation,
    Provenance,
};
use rustnx::data::{DbContext, DbContextOptions, DbPool};
use store::{
    CommodityProfileRepository, MarketPriceRepository, NetworkRepository, PriceRepository,
};

async fn connect() -> Option<DbContext> {
    let url = std::env::var("Database__ConnectionString").ok()?;
    match DbPool::connect(&DbContextOptions::new(&url)).await {
        Ok(pool) => Some(DbContext::new(pool)),
        Err(error) => {
            eprintln!("skipping: database unavailable ({error})");
            None
        }
    }
}

#[tokio::test]
async fn repositories_work_against_postgis() {
    let Some(db) = connect().await else {
        eprintln!("skipping: Database__ConnectionString is not set");
        return;
    };
    let chili = CommodityCode::new("red_chili").unwrap();

    // Entity path through DbContext.
    let profile = CommodityProfileRepository::new(db.clone())
        .find(&chili, "")
        .await
        .expect("find profile")
        .expect("seeded red_chili profile");
    assert!((profile.q10 - 2.5).abs() < 1e-9);

    // PostGIS: GeoJSON rendering and ST_DWithin.
    let network = NetworkRepository::new(db.clone());
    let nodes = network.list_nodes().await.expect("nodes");
    let garut = nodes.iter().find(|n| n.id == "garut").expect("garut node");
    assert!(garut.geojson.contains("\"type\":\"Point\""));

    // Within 30 km of Garut town: the Garut -> Nagreg leg.
    let near = network
        .segments_within_km(107.906, -7.212, 30.0)
        .await
        .expect("segments within km");
    assert!(near.iter().any(|s| s.from_node == "garut"));

    // Corridor routes are assembled with their destination.
    let routes = network.corridor_routes().await.expect("routes");
    // The seeded network grows with each expansion, so check shape, not a fixed count.
    assert!(!routes.is_empty());
    assert!(
        routes
            .iter()
            .all(|route| route.origin().is_some() && route.destination().is_some())
    );
    let to_jakarta = routes
        .iter()
        .find(|route| route.summary.id == "garut_kramat_jati")
        .expect("garut_kramat_jati corridor");
    assert!(!to_jakarta.segments.is_empty());
    assert_eq!(
        to_jakarta.destination().map(|(id, _)| id),
        Some("kramat_jati")
    );
    assert_eq!(to_jakarta.origin().map(|(id, _)| id), Some("garut"));

    node_prices_follow_the_series_mapping(&db, &chili).await;

    // Price write + batched read. Rows from this test are removed before and after, so pointing
    // the test at a real database never leaves a fake "latest price" behind.
    remove_test_prices(&db).await;
    let prices = PriceRepository::new(db.clone());
    let ts = Utc::now();
    prices
        .insert(&PriceObservation {
            node_id: "kramat_jati".into(),
            commodity: chili.clone(),
            grade: Grade::A,
            chain_level: ChainLevel::Wholesale,
            price: 51_000.0,
            unit: "IDR/kg".into(),
            ts,
            provenance: Provenance::new(TEST_SOURCE, "integration_test", ts),
            confidence: 1.0,
        })
        .await
        .expect("insert observation");
    let latest = prices
        .latest_for_nodes(
            &["kramat_jati".into()],
            &chili,
            ChainLevel::Wholesale,
            Grade::A,
        )
        .await
        .expect("latest for nodes");
    assert_eq!(latest.get("kramat_jati").copied(), Some(51_000.0));
    remove_test_prices(&db).await;
}

const TEST_SOURCE: &str = "integration_test";

async fn remove_test_prices(db: &DbContext) {
    let pg = db.pool().as_postgres().expect("postgres backend");
    sqlx::query("DELETE FROM price_observations WHERE source = $1")
        .bind(TEST_SOURCE)
        .execute(pg)
        .await
        .expect("remove test prices");
}

/// Variant used only by this test, so cleanup never touches real published prices.
const TEST_VARIANT: &str = "integration_test";

/// `node_price_series` maps both Bandung markets to Kota Bandung's PIHPS wholesale series; the
/// newest day inside the window wins and days outside it are ignored.
async fn node_prices_follow_the_series_mapping(db: &DbContext, chili: &CommodityCode) {
    remove_test_market_prices(db).await;
    let repository = MarketPriceRepository::new(db.clone());
    let day = |d| NaiveDate::from_ymd_opt(2000, 1, d).unwrap();
    for (observed_on, price) in [(day(1), 40_000.0), (day(2), 42_000.0), (day(9), 99_000.0)] {
        repository
            .upsert(
                &MarketPrice {
                    source: "pihps".into(),
                    location: PriceLocation {
                        level: LocationLevel::Regency,
                        source_ref: "27".into(),
                        name: "Kota Bandung".into(),
                        region_code: None,
                        province: Some("Jawa Barat".into()),
                        market_type: Some("wholesale".into()),
                    },
                    commodity: chili.clone(),
                    variant: TEST_VARIANT.into(),
                    source_label: "integration test".into(),
                    chain_level: ChainLevel::Wholesale,
                    price,
                    unit: "IDR/kg".into(),
                    observed_on,
                },
                None,
                Utc::now(),
            )
            .await
            .expect("upsert market price");
    }

    let latest = repository
        .latest_for_nodes(
            &["caringin".into(), "gedebage".into(), "garut".into()],
            chili,
            TEST_VARIANT,
            ChainLevel::Wholesale,
            day(1),
            day(5),
        )
        .await
        .expect("latest for nodes");
    remove_test_market_prices(db).await;

    for market in ["caringin", "gedebage"] {
        let price = &latest.get(market).expect("mapped market").stored.price;
        assert_eq!(price.price, 42_000.0);
        assert_eq!(price.observed_on, day(2));
    }
    assert!(
        !latest.contains_key("garut"),
        "garut has no wholesale series"
    );
}

async fn remove_test_market_prices(db: &DbContext) {
    let pg = db.pool().as_postgres().expect("postgres backend");
    sqlx::query("DELETE FROM market_prices WHERE variant = $1")
        .bind(TEST_VARIANT)
        .execute(pg)
        .await
        .expect("remove test market prices");
}
