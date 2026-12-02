use std::collections::HashMap;

use pretty_assertions::assert_eq;
use serde::{Deserialize, Serialize};

use crate::test_fixtures::{Echo, Explode, Issued, Slow, TestCommands};
use crate::testing::{Channel, Sample, check_event, check_message, check_serializable};
use crate::{Message, NoFailure, Write};

impl Sample for Slow {
    fn samples() -> Vec<Self> {
        vec![Self { millis: 1 }]
    }
}

impl Sample for Explode {
    fn samples() -> Vec<Self> {
        vec![Self]
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct Smuggles {
    by_pair: HashMap<(i32, i32), String>,
}

impl Sample for Smuggles {
    fn samples() -> Vec<Self> {
        vec![Self {
            by_pair: HashMap::from([((1, 2), "pair".to_owned())]),
        }]
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct Lossy(f64);

impl Sample for Lossy {
    fn samples() -> Vec<Self> {
        vec![Self(f64::NAN)]
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct BadEverywhere;

impl Message for BadEverywhere {
    type Side = Write;
    const TAG: &'static str = "BadEverywhere";
    type Success = Smuggles;
    type Failure = Lossy;
}

impl Sample for BadEverywhere {
    fn samples() -> Vec<Self> {
        vec![Self]
    }
}

#[test]
fn passes_a_group_whose_every_channel_is_json_representable() {
    let problems = check_serializable::<TestCommands>()
        .message::<Echo>()
        .message::<Slow>()
        .message::<Explode>()
        .finish();
    assert_eq!(problems, vec![]);
}

#[test]
fn reports_a_message_of_the_group_the_check_was_not_given() {
    let problems = check_serializable::<TestCommands>()
        .message::<Echo>()
        .finish();
    let tags: Vec<_> = problems.iter().map(|p| p.tag.as_str()).collect();
    assert_eq!(tags, vec!["Slow", "Explode"]);
}

#[test]
fn names_every_offending_channel_not_just_the_first() {
    let channels: Vec<_> = check_message::<BadEverywhere>()
        .into_iter()
        .map(|problem| problem.channel)
        .collect();
    assert_eq!(channels, vec![Channel::Success, Channel::Failure]);
}

#[test]
fn says_nothing_about_channels_that_carry_nothing() {
    assert!(NoFailure::samples().is_empty());
    assert_eq!(check_message::<Explode>(), vec![]);
}

#[test]
fn checks_events_too() {
    assert_eq!(check_event::<Issued>(), vec![]);
}

#[test]
fn persistence_unavailable_has_a_sample_that_round_trips() {
    let samples = <unit_of_work_core::PersistenceUnavailable as Sample>::samples();
    assert!(!samples.is_empty());
    for sample in samples {
        let encoded = serde_json::to_value(&sample).unwrap();
        let decoded: unit_of_work_core::PersistenceUnavailable =
            serde_json::from_value(encoded).unwrap();
        assert_eq!(decoded, sample);
    }
}
