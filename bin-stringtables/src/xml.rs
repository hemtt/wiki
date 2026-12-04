//! `stringtable.xml`: `<Project><Package name><Container name><Key ID><English>...`

use std::collections::BTreeMap;

use arma3_wiki_model::StringtableKey;
use quick_xml::{Reader, events::Event};

/// Every key of a stringtable, with the languages it has.
///
/// # Errors
/// If the XML is malformed.
pub fn parse(content: &str) -> Result<Vec<StringtableKey>, String> {
    let content = content.trim_start_matches('\u{feff}');
    let mut reader = Reader::from_str(content);
    let mut keys = Vec::new();
    let mut package = None;
    let mut container = None;
    let mut key: Option<StringtableKey> = None;
    // the language element being read, and its text so far
    let mut language: Option<(String, String)> = None;
    loop {
        let event = reader
            .read_event()
            .map_err(|e| format!("at byte {}: {e}", reader.buffer_position()))?;
        match event {
            Event::Start(e) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                let attr = |n: &str| {
                    e.try_get_attribute(n)
                        .ok()
                        .flatten()
                        .and_then(|a| a.unescape_value().ok())
                        .map(|v| v.to_string())
                };
                match name.to_ascii_lowercase().as_str() {
                    "package" => package = attr("name"),
                    "container" => container = attr("name"),
                    "key" => {
                        key = attr("ID").or_else(|| attr("id")).map(|id| StringtableKey {
                            id,
                            package: package.clone(),
                            container: container.clone(),
                            text: BTreeMap::new(),
                        });
                    }
                    _ if key.is_some() && language.is_none() => {
                        language = Some((name, String::new()));
                    }
                    _ => {}
                }
            }
            Event::Text(t) => {
                if let Some((_, text)) = language.as_mut() {
                    text.push_str(&t.unescape().map_err(|e| e.to_string())?);
                }
            }
            Event::CData(c) => {
                if let Some((_, text)) = language.as_mut() {
                    text.push_str(&String::from_utf8_lossy(&c));
                }
            }
            Event::End(e) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if language.as_ref().is_some_and(|(l, _)| *l == name) {
                    let (lang, text) = language.take().expect("checked");
                    if let Some(key) = key.as_mut() {
                        key.text.insert(lang, text);
                    }
                    continue;
                }
                match name.to_ascii_lowercase().as_str() {
                    "key" => keys.extend(key.take()),
                    "container" => container = None,
                    "package" => package = None,
                    _ => {}
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(keys)
}

#[cfg(test)]
mod tests {
    #[test]
    fn keys_and_languages() {
        let xml = "\u{feff}<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<Project name=\"A3\"><Package name=\"Core\"><Container name=\"UI\">\n<Key ID=\"STR_A\"><Original>Hello &amp; bye</Original><English>Hello &amp; bye</English><German>Hallo</German></Key>\n<Key ID=\"STR_B\"><English><![CDATA[<b>bold</b>]]></English></Key>\n</Container></Package></Project>";
        let keys = super::parse(xml).expect("parses");
        assert_eq!(keys.len(), 2);
        assert_eq!(keys[0].id, "STR_A");
        assert_eq!(keys[0].package.as_deref(), Some("Core"));
        assert_eq!(keys[0].container.as_deref(), Some("UI"));
        assert_eq!(keys[0].english(), Some("Hello & bye"));
        assert_eq!(keys[0].text["German"], "Hallo");
        assert_eq!(keys[1].english(), Some("<b>bold</b>"));
    }
}
