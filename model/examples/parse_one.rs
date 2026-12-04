//! Parse one wikitext file with panics visible: `cargo run -p arma3-wiki-model --example parse_one -- <name> <file>`
#![allow(
    clippy::disallowed_methods,
    reason = "a debugging helper; the model has no fs-err dependency"
)]
use arma3_wiki_model::parser::command::CommandParser;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let source = std::fs::read_to_string(&args[2]).expect("readable");
    match arma3_wiki_model::Command::parse(&args[1], &source) {
        Ok((c, errors)) => println!(
            "{}\nerrors: {errors:?}",
            serde_yaml::to_string(&c).expect("serializes")
        ),
        Err(e) => println!("error: {e}"),
    }
}
