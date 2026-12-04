//! Fixes for single pages that are too irregular to parse, applied to the
//! wikitext before parsing (the wiki itself is not changed).
//!
//! Prefer a parser rule when a pattern appears on more than one page, or an
//! edit queued with `arma3-wiki-edit` when the page can follow `WIKI_STYLE.md`.
//! Each fix is a find/replace that does nothing if the page has changed, so a
//! stale fix shows up as a parse failure rather than a wrong result.

/// `(command, [(find, replace)])`
const FIXUPS: &[(&str, &[(&str, &str)])] = &[(
    // `[..., argumentArray1, argumentArray2, ..., forceRadio]`: the format of
    // the argument arrays comes after `(Optional)`, and forceRadio's type is
    // interrupted by a note. (The element after `...` is handled in
    // `syntax::split_trailing`.)
    "kbTell",
    &[
        (
            "|p5= argumentArrayN: [[Array]] - (Optional) format [argumentName, argumentValue, argumentText, argumentSpeech]:",
            "|p5= argumentArrayN: [[Array]] with [argumentName, argumentValue, argumentText, argumentSpeech] - (Optional) an argument for the sentence",
        ),
        (
            "|p6= forceRadio: [[Boolean]], [[Number]] or [[String]] (''last value of the array'') - (Optional)",
            "|p6= forceRadio: [[Boolean]], [[Number]] or [[String]] - (Optional) last value of the array, one of:",
        ),
        ("\n* [[Boolean]] true/false", "\n* [[Boolean]] - true/false"),
        ("\n* [[Number]] 1-10", "\n* [[Number]] - 1-10"),
        (
            "\n* [[String]] name of radio",
            "\n* [[String]] - name of radio",
        ),
    ],
)];

/// Apply the fixes for `command`, if it has any.
#[must_use]
pub fn apply(command: &str, source: String) -> String {
    let Some((_, fixes)) = FIXUPS.iter().find(|(name, _)| *name == command) else {
        return source;
    };
    fixes.iter().fold(source, |source, (find, replace)| {
        source.replacen(find, replace, 1)
    })
}
