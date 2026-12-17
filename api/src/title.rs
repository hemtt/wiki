//! Page title helpers.
//!
//! Three forms of a page's identity are in use:
//! - **title**: the `MediaWiki` title, as the API returns it (`a == b`)
//! - **key**: the URL path form (`a_%3D%3D_b`), used for file names in the
//!   cache, `dist/commands` and `edits/`
//! - **command name**: the SQF command the page documents (`==`)

/// Convert a title to its URL key, the same way `MediaWiki`'s `wfUrlencode` does.
#[must_use]
pub fn to_key(title: &str) -> String {
    let title = title.trim().replace(' ', "_");
    let mut out = String::with_capacity(title.len());
    for ch in title.chars() {
        if ch.is_ascii_alphanumeric()
            || matches!(
                ch,
                '-' | '_' | '.' | ';' | ':' | '@' | '$' | '!' | '*' | '(' | ')' | ',' | '/' | '~'
            )
        {
            out.push(ch);
        } else {
            let mut buf = [0u8; 4];
            for byte in ch.encode_utf8(&mut buf).bytes() {
                use std::fmt::Write;
                let _ = write!(out, "%{byte:02X}");
            }
        }
    }
    out
}

/// Convert a URL key (or a title) back to a title.
#[must_use]
pub fn to_title(key: &str) -> String {
    urlencoding::decode(key)
        .map_or_else(|_| key.to_string(), std::borrow::Cow::into_owned)
        .replace('_', " ")
}

/// Normalise anything a user might type (title, key, or full URL) to a key.
#[must_use]
pub fn normalize(input: &str) -> String {
    let input = input.trim();
    let input = input
        .strip_prefix("https://community.bistudio.com/wiki/")
        .or_else(|| input.strip_prefix("http://community.bistudio.com/wiki/"))
        .unwrap_or(input);
    let input = input.split(['?', '#']).next().unwrap_or(input);
    to_key(&to_title(input))
}

/// Characters a key or name may have that a file name can't: `/` anywhere, the
/// others on Windows, where one such file fails the checkout of the dist branch.
const FILE_ESCAPES: [(char, &str); 3] = [('/', "%2F"), ('*', "%2A"), (':', "%3A")];

/// The name, without extension, of the `dist/` file of a key or name.
#[must_use]
pub fn to_file_stem(key: &str) -> String {
    FILE_ESCAPES
        .iter()
        .fold(key.to_string(), |s, (ch, escape)| s.replace(*ch, escape))
}

/// The key or name of a `dist/` file, from its name without extension.
#[must_use]
pub fn from_file_stem(stem: &str) -> String {
    FILE_ESCAPES
        .iter()
        .fold(stem.to_string(), |s, (ch, escape)| {
            s.replace(escape, &ch.to_string())
        })
}

/// The SQF command a page key documents.
#[must_use]
pub fn command_name(key: &str) -> String {
    match key {
        "!_a" => "!",
        "%2B" => "+",
        "a_*_b" => "*",
        "a_/_b" => "/",
        "a_:_b" => ":",
        "a_%3D%3D_b" => "==",
        "a_!%3D_b" => "!=",
        "a_%3D_b" => "=",
        "a_%5E_b" => "^",
        "a_%25_b" => "%",
        "a_%26%26_b" => "&&",
        "a_greater%3D_b" => ">=",
        "a_greater_b" => ">",
        "a_hash_b" => "#",
        "a_less%3D_b" => "<=",
        "a_less_b" => "<",
        "a_or_b" => "||",
        "config_greater_greater_name" => ">>",
        // MediaWiki shows `diag_log` as "diag log": the key has the real name
        _ => {
            return urlencoding::decode(key)
                .map_or_else(|_| key.to_string(), std::borrow::Cow::into_owned);
        }
    }
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys() {
        assert_eq!(to_key("a == b"), "a_%3D%3D_b");
        assert_eq!(to_key("a % b"), "a_%25_b");
        assert_eq!(to_key("a : b"), "a_:_b");
        assert_eq!(to_key("+"), "%2B");
        assert_eq!(to_key("! a"), "!_a");
        assert_eq!(to_key("a greater= b"), "a_greater%3D_b");
        assert_eq!(to_key("setDir"), "setDir");
    }

    #[test]
    fn command_names() {
        assert_eq!(command_name("a_%3D%3D_b"), "==");
        assert_eq!(command_name("setDir"), "setDir");
        assert_eq!(command_name("diag_log"), "diag_log");
        assert_eq!(
            command_name("buldozer_IsEnabledRoadDiag"),
            "buldozer_IsEnabledRoadDiag"
        );
    }

    #[test]
    fn roundtrip() {
        for title in ["a == b", "a % b", "+", "a && b", "a ^ b", "setDir", "-"] {
            assert_eq!(to_title(&to_key(title)), title);
        }
    }

    #[test]
    fn file_stems() {
        for (key, stem) in [
            ("a_*_b", "a_%2A_b"),
            ("a_:_b", "a_%3A_b"),
            ("a_/_b", "a_%2F_b"),
            ("a_%25_b", "a_%25_b"),
            ("setDir", "setDir"),
        ] {
            assert_eq!(to_file_stem(key), stem);
            assert_eq!(from_file_stem(stem), key);
        }
    }

    #[test]
    fn normalizing() {
        assert_eq!(normalize("a == b"), "a_%3D%3D_b");
        assert_eq!(normalize("a_%3D%3D_b"), "a_%3D%3D_b");
        assert_eq!(
            normalize("https://community.bistudio.com/wiki/doArtilleryFire?action=raw"),
            "doArtilleryFire"
        );
    }
}
