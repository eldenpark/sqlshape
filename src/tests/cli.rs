//! The command line: flags a command does not take.

use crate::unknown_flag;

#[test]
fn a_flag_the_command_does_not_take_is_named() {
    assert_eq!(unknown_flag("fix", &["--write"]), None);
    assert_eq!(unknown_flag("fix", &["--writ"]), Some("--writ"));
    assert_eq!(unknown_flag("fix", &["--all"]), Some("--all"));
    assert_eq!(unknown_flag("check", &["--all", "--write-baseline"]), None);
    assert_eq!(unknown_flag("check", &["--stdout"]), Some("--stdout"));
}
