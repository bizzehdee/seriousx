//! Lets `seriousx.exe`, a GUI program on Windows so that no terminal opens
//! with its window (#204), write to the terminal it was started from.
//! Elsewhere it does nothing. It knows no other crate of the project.
//!
//! Standard input never reads from that terminal: cmd and PowerShell do not
//! wait for a GUI program, so they read the same keys. Only a file or a pipe
//! the parent gave is kept as input.

#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(windows)]
mod windows;

/// Writes standard output and standard error to the parent process's
/// terminal where the parent gave neither a file nor a pipe for them, and
/// takes standard input away from any terminal. Call it first in `main`,
/// before anything is written or read. A program started with no terminal,
/// from Explorer or the Start menu, keeps writing nowhere.
pub fn attach_to_parent_terminal() {
    #[cfg(windows)]
    windows::attach_to_parent_terminal();
}

/// What a standard handle referred to when the process started.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Given {
    /// No handle, or one that refers to nothing.
    Nothing,
    /// A console.
    Console,
    /// A file, a pipe or a device that is not a console.
    Other,
}

/// What a standard handle is to hold.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Use {
    /// The handle the parent gave.
    Given,
    /// The parent's console.
    ParentConsole,
    /// No handle.
    Nothing,
}

/// The standard handles to set, from what the process was given.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Plan {
    input: Use,
    output: Use,
    error: Use,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Plan {
    fn new(input: Given, output: Given, error: Given) -> Self {
        Self {
            input: match input {
                Given::Other => Use::Given,
                Given::Nothing | Given::Console => Use::Nothing,
            },
            output: Self::for_output(output),
            error: Self::for_output(error),
        }
    }

    /// A console handle is replaced too: whether a GUI program can write
    /// to a console it is not attached to is not documented.
    fn for_output(given: Given) -> Use {
        match given {
            Given::Other => Use::Given,
            Given::Nothing | Given::Console => Use::ParentConsole,
        }
    }

    fn needs_parent_console(self) -> bool {
        self.output == Use::ParentConsole || self.error == Use::ParentConsole
    }

    /// The plan when the parent has no console to attach to: each output
    /// keeps what it was given.
    fn without_parent_console(self) -> Self {
        let keep = |use_| match use_ {
            Use::ParentConsole => Use::Given,
            other => other,
        };
        Self {
            input: self.input,
            output: keep(self.output),
            error: keep(self.error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_or_pipe_from_the_parent_is_kept_for_every_stream() {
        let plan = Plan::new(Given::Other, Given::Other, Given::Other);

        assert_eq!(
            plan,
            Plan {
                input: Use::Given,
                output: Use::Given,
                error: Use::Given,
            }
        );
        assert!(!plan.needs_parent_console());
    }

    #[test]
    fn outputs_with_nothing_take_the_parent_console_and_input_stays_empty() {
        let plan = Plan::new(Given::Nothing, Given::Nothing, Given::Nothing);

        assert_eq!(
            plan,
            Plan {
                input: Use::Nothing,
                output: Use::ParentConsole,
                error: Use::ParentConsole,
            }
        );
        assert!(plan.needs_parent_console());
    }

    #[test]
    fn a_console_given_as_input_is_taken_away() {
        let plan = Plan::new(Given::Console, Given::Other, Given::Other);

        assert_eq!(plan.input, Use::Nothing);
        assert!(!plan.needs_parent_console());
    }

    #[test]
    fn a_console_given_as_output_is_replaced_by_the_parent_console() {
        let plan = Plan::new(Given::Other, Given::Console, Given::Other);

        assert_eq!(plan.output, Use::ParentConsole);
        assert_eq!(plan.error, Use::Given);
        assert!(plan.needs_parent_console());
    }

    #[test]
    fn a_redirected_output_keeps_its_file_when_the_error_stream_needs_the_console() {
        let plan = Plan::new(Given::Nothing, Given::Other, Given::Nothing);

        assert_eq!(plan.output, Use::Given);
        assert_eq!(plan.error, Use::ParentConsole);
    }

    #[test]
    fn without_a_parent_console_each_output_keeps_what_it_was_given() {
        let plan = Plan::new(Given::Console, Given::Nothing, Given::Other).without_parent_console();

        assert_eq!(
            plan,
            Plan {
                input: Use::Nothing,
                output: Use::Given,
                error: Use::Given,
            }
        );
    }
}
