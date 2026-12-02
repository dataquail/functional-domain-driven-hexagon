use pretty_assertions::assert_eq;

use crate::test_fixtures::{
    ClashingCommandHandlers, ClashingCommands, Echo, FindThing, OtherCommands, Probe, TestCommands,
    TestQueries, other_dispatcher, query_dispatcher, test_dispatcher,
};
use crate::testing::RecordingCommandBus;
use crate::{
    BusOptions, Dispatcher, DispatcherOptions, DuplicateDispatchTag, MissingHandler,
    UnroutableTags, handler, handlers_of, make_command_bus, make_query_bus, merge_dispatch_tables,
};

#[test]
fn merging_routes_every_contributing_modules_tags() {
    let table = merge_dispatch_tables([
        test_dispatcher(&Probe::default()).table(),
        other_dispatcher().table(),
    ])
    .expect("no clash");
    assert_eq!(
        table.tags().collect::<Vec<_>>(),
        vec!["Echo", "Explode", "Other", "Slow"]
    );
}

#[test]
fn merging_rejects_a_tag_claimed_by_two_modules_naming_it() {
    let clashing = Dispatcher::new(
        handlers_of(ClashingCommandHandlers {
            echo: handler(|_: Echo| async { Ok(String::new()) }),
        }),
        DispatcherOptions::<ClashingCommands>::new(),
    );
    let error =
        merge_dispatch_tables([test_dispatcher(&Probe::default()).table(), clashing.table()]).err();
    assert_eq!(
        error,
        Some(DuplicateDispatchTag {
            tag: "Echo".to_owned()
        })
    );
}

#[test]
fn building_rejects_a_declared_tag_nothing_routes_naming_it() {
    let table = merge_dispatch_tables([test_dispatcher(&Probe::default()).table()]).expect("merge");
    let error = make_command_bus(
        table,
        BusOptions::new()
            .declared_in::<TestCommands>()
            .declared_in::<OtherCommands>(),
    )
    .err();
    assert_eq!(
        error,
        Some(UnroutableTags {
            bus: "CommandBus".to_owned(),
            tags: vec!["Other".to_owned()],
        })
    );
    assert_eq!(
        error.map(|error| error.to_string()),
        Some(
            "[CommandBus] declared tags that nothing routes: 'Other'. Is every module's dispatch surface merged at the composition root?"
                .to_owned()
        )
    );
}

#[test]
fn building_allows_a_table_that_routes_more_than_was_declared() {
    let table = merge_dispatch_tables([
        test_dispatcher(&Probe::default()).table(),
        other_dispatcher().table(),
    ])
    .expect("merge");
    let bus = make_command_bus(table, BusOptions::new().declared_in::<OtherCommands>())
        .expect("complete");
    assert_eq!(bus.tags().len(), 4);
}

#[tokio::test]
async fn the_bus_resolves_with_the_messages_declared_channels() {
    let table = merge_dispatch_tables([test_dispatcher(&Probe::default()).table()]).expect("merge");
    let bus =
        make_command_bus(table, BusOptions::new().declared_in::<TestCommands>()).expect("complete");
    let result = bus
        .execute(Echo {
            subject: "bus".to_owned(),
        })
        .await;
    assert_eq!(result.ok(), Some("echo:bus".to_owned()));
}

#[tokio::test]
async fn dispatching_a_tag_nothing_routes_is_a_defect_naming_the_bus_and_tag() {
    let bus = make_command_bus(Default::default(), BusOptions::new()).expect("nothing declared");
    let failure = bus
        .execute(Echo {
            subject: "x".to_owned(),
        })
        .await
        .expect_err("unrouted");
    assert_eq!(
        failure
            .as_defect()
            .and_then(|d| d.downcast_ref::<MissingHandler>().cloned()),
        Some(MissingHandler {
            bus: "CommandBus".to_owned(),
            tag: "Echo".to_owned()
        })
    );
}

#[tokio::test]
async fn the_query_bus_routes_queries() {
    let table = merge_dispatch_tables([query_dispatcher().table()]).expect("merge");
    let bus =
        make_query_bus(table, BusOptions::new().declared_in::<TestQueries>()).expect("complete");
    let found = bus
        .execute(FindThing {
            id: "known".to_owned(),
        })
        .await;
    assert_eq!(found.ok(), Some(Some("thing".to_owned())));
}

#[tokio::test]
async fn a_recording_bus_records_payloads_and_answers_from_null_or_a_programmed_response() {
    let recording = RecordingCommandBus::new();
    let bus = recording.bus();
    let unprogrammed = bus
        .execute(Echo {
            subject: "first".to_owned(),
        })
        .await;
    assert!(
        unprogrammed
            .as_ref()
            .err()
            .and_then(|f| f.as_defect())
            .is_some()
    );

    recording.respond(|echo: &Echo| Ok(format!("recorded:{}", echo.subject)));
    let programmed = bus
        .execute(Echo {
            subject: "second".to_owned(),
        })
        .await;
    assert_eq!(programmed.ok(), Some("recorded:second".to_owned()));

    let unit = bus.execute(crate::test_fixtures::Other).await;
    assert!(unit.is_ok());

    assert_eq!(
        recording.payloads_for::<Echo>(),
        vec![
            Echo {
                subject: "first".to_owned()
            },
            Echo {
                subject: "second".to_owned()
            }
        ]
    );
    assert_eq!(recording.all().len(), 3);
}
