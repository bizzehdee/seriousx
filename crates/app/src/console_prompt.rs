//! The choice of a console in the terminal, when the account has several.

use std::io::{self, BufRead, IsTerminal, Write};

use seriousx_signalling::Console;

use crate::session::ConsoleAnswer;

/// Asks which of `consoles` to use, in the terminal. Cannot ask when
/// standard input is not a terminal; gives no answer when it ends first.
pub fn ask_in_terminal(consoles: &[Console]) -> ConsoleAnswer {
    let input = io::stdin();
    if !input.is_terminal() {
        return ConsoleAnswer::CannotAsk;
    }
    let entries: Vec<_> = consoles
        .iter()
        .map(|console| (console.name(), console.power_state()))
        .collect();
    // A terminal that fails to read or write gives no answer.
    match ask(&entries, &mut input.lock(), &mut io::stdout().lock()) {
        Ok(Some(position)) => ConsoleAnswer::Chosen(position),
        Ok(None) | Err(_) => ConsoleAnswer::NoAnswer,
    }
}

/// Lists `consoles` (name, power state) with numbers from 1, and reads
/// numbers until one names a console or the input ends.
fn ask(
    consoles: &[(&str, &str)],
    input: &mut impl BufRead,
    out: &mut impl Write,
) -> io::Result<Option<usize>> {
    writeln!(out, "The account has {} consoles:", consoles.len())?;
    for (number, (name, power_state)) in consoles.iter().enumerate() {
        writeln!(out, "  {}. {name} ({power_state})", number + 1)?;
    }
    let mut answer = String::new();
    loop {
        write!(
            out,
            "Which console? Enter a number from 1 to {}: ",
            consoles.len()
        )?;
        out.flush()?;
        answer.clear();
        if input.read_line(&mut answer)? == 0 {
            writeln!(out)?;
            return Ok(None);
        }
        let answer = answer.trim();
        match answer.parse::<usize>() {
            Ok(number) if (1..=consoles.len()).contains(&number) => return Ok(Some(number - 1)),
            _ => writeln!(out, "There is no console {answer}.")?,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONSOLES: [(&str, &str); 2] = [("Lounge", "On"), ("Study", "ConnectedStandby")];

    fn run(input: &str) -> (Option<usize>, String) {
        let mut out = Vec::new();
        let chosen = ask(&CONSOLES, &mut input.as_bytes(), &mut out).unwrap();
        (chosen, String::from_utf8(out).unwrap())
    }

    #[test]
    fn the_consoles_are_listed_with_their_power_state_and_a_number_chooses_one() {
        let (chosen, out) = run("2\n");

        assert_eq!(chosen, Some(1));
        assert_eq!(
            out,
            "The account has 2 consoles:\n  1. Lounge (On)\n  2. Study (ConnectedStandby)\n\
             Which console? Enter a number from 1 to 2: "
        );
    }

    #[test]
    fn a_number_outside_the_list_or_a_word_is_asked_again() {
        let (chosen, out) = run("3\n0\nfirst\n 1 \n");

        assert_eq!(chosen, Some(0));
        assert!(out.contains("There is no console 3.\n"));
        assert!(out.contains("There is no console 0.\n"));
        assert!(out.contains("There is no console first.\n"));
        assert_eq!(out.matches("Which console?").count(), 4);
    }

    #[test]
    fn the_end_of_the_input_chooses_nothing() {
        assert_eq!(run("").0, None);
        assert_eq!(run("5\n").0, None);
    }
}
