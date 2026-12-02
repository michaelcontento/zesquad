//! What the trace exporter's filter lets through. Alone in its own test binary: `tracing`
//! caches whether each callsite is wanted process-wide, so other tests hitting the same
//! callsites with no subscriber at the same moment could switch them off for this one.

use std::sync::{Arc, Mutex};

use tracing_subscriber::Layer as _;
use tracing_subscriber::layer::SubscriberExt as _;
use zesquad::db;
use zesquad_core::Region;
use zesquad_core::auctions::{DAY, ItemPrices, Snapshot};

/// The names of the spans the filter lets through.
#[derive(Clone, Default)]
struct Exported(Arc<Mutex<Vec<String>>>);

impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for Exported {
    fn on_new_span(
        &self,
        attrs: &tracing::span::Attributes<'_>,
        _: &tracing::span::Id,
        _: tracing_subscriber::layer::Context<'_, S>,
    ) {
        self.0
            .lock()
            .unwrap()
            .push(attrs.metadata().name().to_owned());
    }
}

#[tokio::test]
async fn condensing_a_day_is_exported_and_checking_for_one_is_not() {
    let exported = Exported::default();
    let subscriber = tracing_subscriber::registry().with(
        exported
            .clone()
            .with_filter(zesquad::telemetry::part_of_something()),
    );
    let _guard = tracing::subscriber::set_default(subscriber);

    let dir = tempfile::tempdir().unwrap();
    let pool = db::open(&dir.path().join("test.db"), Region::Eu)
        .await
        .unwrap();
    let first_day = 20_000 * DAY;
    let snapshot = Snapshot {
        items: vec![ItemPrices {
            item: 2589,
            min_price: 50,
            median_price: 100,
            quantity: 10,
            auctions: 2,
        }],
        fingerprint: 1,
    };
    db::store_auctions(&pool, Region::Eu, 110, first_day, &snapshot)
        .await
        .unwrap();
    exported.0.lock().unwrap().clear();

    // The day isn't over: nothing to do, nothing to trace.
    db::condense_auctions(&pool, Region::Eu, 110, first_day + 60, 7)
        .await
        .unwrap();
    assert_eq!(*exported.0.lock().unwrap(), Vec::<String>::new());

    db::condense_auctions(&pool, Region::Eu, 110, first_day + DAY + 60, 7)
        .await
        .unwrap();
    let names = exported.0.lock().unwrap().clone();
    for name in ["condense auctions", "condense day", "prune auctions"] {
        assert!(
            names.iter().any(|n| n == name),
            "{name} missing from {names:?}"
        );
    }
}
