//! `update` tests: a load that ended without an answer (RFC 046, job S2): which sentence, and which
//! screen.
//!
//! Two sentences, decided by the architect so that the interface does not mislead: "too complex" for
//! a time limit, a memory limit and a crash while drawing (the drawing's fault, as far as anyone can
//! tell), "could not be run" when the worker could not be started or said something unreadable (the
//! program's or the machine's). An error the work itself reported keeps its own text. Cancel says
//! nothing.

use super::support::dummy_result_assets;
use super::support::{finished, loading, only_toast_body};
use super::*;
use crate::worker::Failure;
use crate::worker::tests::support::Bad;
use logolig_i18n::{Locale, Translator};

const COMPLEX: [fn() -> Failure; 3] = [
    || Failure::TooLong,
    || Failure::TooMuchMemory,
    || Failure::Died("exit status: 101".into()),
];

fn could_not_run() -> [Failure; 4] {
    [
        Failure::CouldNotStart("No such file or directory".into()),
        Failure::NoAnswer,
        Failure::BadAnswer(Bad::Truncated),
        Failure::BadRequest(Bad::Truncated),
    ]
}

fn in_language(locale: Locale) -> AppState {
    AppState {
        translator: Translator::for_locale(locale),
        ..AppState::default()
    }
}

/// The first file of the session: the sentence, and the start screen, in both languages.
#[test]
fn each_failure_has_its_sentence_on_the_first_file() {
    for locale in [Locale::En, Locale::Ja] {
        for (failures, key) in [
            (
                COMPLEX.map(|f| f()).to_vec(),
                MessageKey::ToastSvgTooComplexBody,
            ),
            (could_not_run().to_vec(), MessageKey::ToastSvgNotRunBody),
        ] {
            for failure in failures {
                let mut state = in_language(locale);
                let _ = update(&mut state, Message::FileDropped(PathBuf::from("a.svg")));
                let what = format!("{locale:?} {failure:?}");
                let _ = update(&mut state, finished(1, Err(failure)));
                assert_eq!(state.screen, Screen::Empty, "{what}");
                assert_eq!(only_toast_body(&state), state.translator.t(key), "{what}");
                assert_eq!(
                    state.toasts[0].title,
                    state.translator.t(MessageKey::ToastErrorTitle),
                    "{what}: the error title"
                );
                assert!(state.load_stop.is_none(), "{what}: the load is over");
            }
        }
    }
}

/// The text of how the worker died or why it did not start is not shown (the program has no log
/// for it, and does not get one).
#[test]
fn the_how_of_a_death_is_not_shown() {
    let mut state = loading("a.svg");
    let _ = update(
        &mut state,
        finished(1, Err(Failure::Died("signal: 9 (SIGKILL) SECRET".into()))),
    );
    let shown = format!("{:?}", state.toasts);
    assert!(
        !shown.contains("SECRET") && !shown.contains("SIGKILL"),
        "{shown}"
    );
}

/// An error of the work itself is shown in its own words, as today.
#[test]
fn an_error_of_the_work_keeps_its_own_text() {
    let mut state = loading("notes.txt");
    let error = AppError::unsupported_file("notes.txt");
    let own = state.translator.translate_error(&error);
    let _ = update(&mut state, finished(1, Err(Failure::Work(error))));
    assert_eq!(only_toast_body(&state), own);
    assert_eq!(state.screen, Screen::Empty);
}

/// With a result on screen before the file, a failure returns to it (the rule of a rejected file,
/// RFC 011 / 014), with the sentence.
#[test]
fn a_failure_returns_to_the_result_that_was_showing() {
    for failure in [Failure::TooLong, Failure::NoAnswer] {
        let mut state = AppState {
            screen: Screen::Result,
            result_assets: Some(dummy_result_assets()),
            source_path: Some(PathBuf::from("first.svg")),
            ..AppState::default()
        };
        let _ = update(
            &mut state,
            Message::FileDropped(PathBuf::from("second.svg")),
        );
        assert_eq!(state.screen, Screen::Converting);
        let _ = update(&mut state, finished(1, Err(failure)));
        assert_eq!(state.screen, Screen::Result);
        assert!(state.result_assets.is_some(), "the old result is intact");
        assert_eq!(state.source_path, Some(PathBuf::from("first.svg")));
        assert_eq!(state.toasts.len(), 1);
    }
}
