# The window's languages: files, lookup and the language shown

Task [#243](https://github.com/bizzehdee/seriousx/issues/243). Written on 2026-12-26, with the language files.

## The question

The window's text was written in the Rust sources. It moves to one file for each language, and the drawing code needs a way to a text in the language shown, from every place that makes one.

## The files

`crates/app/data/languages/<tag>.json`, one object with a flat list of keys. `en.json` has every text. A key names where the text is used and what it is, `settings.volume_help`. A value is one of:

- a sentence, with a value's place as a name in braces: `"Turn off {console}?"`. A sentence is never put together from translated pieces, as word order differs between languages.
- an object with `one` and `other`, for a text about a number, whose place is `{count}`. French and Brazilian Portuguese use `one` for none too.

`language.name` is the language's own name for itself. JSON needs no new dependency: the client already reads it with `serde_json`.

## The lookup

The build script reads the files and writes the code (`crates/app/build/language_texts.rs`): a function for each key, with its places as arguments, such as `text::console_turn_off_question(name)`, and a table of every language's texts. So:

- a key or a place that the code gets wrong does not compile, and a key that nothing uses is dead code, which `clippy` refuses;
- a language file with a key that English lacks, other places than English, or no name of its own fails the build;
- a text that a language lacks shows in English, and a test lists it;
- nothing is read from the disk or the network when the client runs.

| Other way | Why not |
|---|---|
| Keys as strings, looked up when drawn | A wrong key shows only when the text does; a test would have to read the sources. |
| Fluent, or another translation library | A new dependency and file format, for grammar that these texts do not need. |

## The language shown

It is one value for the whole program, an atomic number in `text.rs`. The texts come from many functions, on the draw thread and on the threads that save a replay or a screenshot, and the window has one language at a time, so passing it to each of them would add an argument to nearly every function of the window and say nothing. A test's thread has its own value, so tests side by side do not change each other's.

A line that the window keeps, such as why a session ended, is in the language in which it was made. When the language changes, a kept line without a value in it is looked up again; one with a value stays until it goes.

## What stays in English

The log, the terminal commands with their help and errors, and what a configuration file's error says, also where the window shows it. Names of games, consoles, controllers, folders, codecs, backends and scaling filters are not translated, and neither are the units.

## To add a language

1. Copy `en.json` to a file named for the language's tag, `de.json`, or with a region, `pt-BR.json`.
2. Set `language.name` to the language's own name for itself, and translate the values. Keep the keys, and the places in braces, which can move within the sentence.
3. Leave out a text you cannot translate: it shows in English.
4. If none takes the form for one, as in French, add the tag to `Language::is_one` in `text.rs`.
5. Run `cargo test -p seriousx-app`. `cargo test -p seriousx-app a_text_that_a_language_lacks -- --nocapture` lists the texts left out.

The letters have to be in Open Sans, which is built in: Latin, Greek, Cyrillic and Hebrew. Arabic, Chinese, Japanese and Korean need another font, and languages written from right to left a check of the layout.
