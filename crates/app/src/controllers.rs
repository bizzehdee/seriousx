//! The `controllers` subcommand: the names that `input_device` takes.

use std::io::{self, Write};

/// Writes each controller name on a line of its own, or says that none is
/// connected.
pub fn list_controllers(names: &[String], out: &mut impl Write) -> io::Result<()> {
    if names.is_empty() {
        return writeln!(out, "No controller is connected.");
    }
    for name in names {
        writeln!(out, "{name}")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed(names: &[&str]) -> String {
        let names: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
        let mut out = Vec::new();
        list_controllers(&names, &mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn each_controller_is_on_a_line_of_its_own() {
        assert_eq!(
            listed(&["Generic X-Box pad", "Xbox Wireless Controller"]),
            "Generic X-Box pad\nXbox Wireless Controller\n"
        );
    }

    #[test]
    fn no_controller_is_said_so() {
        assert_eq!(listed(&[]), "No controller is connected.\n");
    }
}
