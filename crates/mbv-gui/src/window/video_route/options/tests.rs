//! The option conversion's own contract (task 8.1): the two `spawn_args` forms
//! the Owner writes become the core options the window sets, and the window's
//! own options follow them.

use rstest::rstest;

use super::core_options;

#[rstest]
#[case::named_value("--idle=yes", "idle", "yes")]
#[case::no_prefix("--no-terminal", "terminal", "no")]
#[case::a_value_with_equals(
    "--script-opts-append=osc-visibility=never",
    "script-opts-append",
    "osc-visibility=never"
)]
fn the_run_option_becomes_the_core_option(
    #[case] option: &str,
    #[case] name: &str,
    #[case] value: &str,
) {
    let pairs = core_options(&[option.to_owned()]).expect("the option converts");
    assert_eq!(pairs.first(), Some(&(name.to_owned(), value.to_owned())));
}

#[test]
fn the_window_options_follow_the_run_options() {
    let pairs = core_options(&["--idle=yes".to_owned()]).expect("the option converts");
    let added = pairs.get(1..).expect("the run option comes first");
    assert_eq!(
        added,
        [
            ("vo".to_owned(), "libmpv".to_owned()),
            (
                "script-opts-append".to_owned(),
                "osc-visibility=never".to_owned()
            ),
            ("terminal".to_owned(), "no".to_owned()),
            ("video-timing-offset".to_owned(), "0".to_owned()),
        ]
    );
}

#[test]
fn an_option_in_neither_form_is_refused_by_name() {
    let error = core_options(&["--idle".to_owned()]).expect_err("the option names no value");
    assert_eq!(error.reason(), "the run's option '--idle' names no value");
}
