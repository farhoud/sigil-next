//! A small reader for `tsconfig.json`: strips a BOM, `//` and `/* */` comments and trailing commas outside string
//! literals, then hands the text to `serde_json`. A file that still fails to parse counts as no config (2A KTD5).
use serde_json::Value;

pub fn parse(text: &str) -> Option<Value> {
    serde_json::from_str(&strip(text)).ok()
}

/// The JSON text without BOM, comments and trailing commas.
pub fn strip(text: &str) -> String {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let chars: Vec<char> = text.chars().collect();
    let mut out: Vec<char> = Vec::with_capacity(chars.len());
    let (mut i, mut in_str) = (0, false);
    while i < chars.len() {
        let c = chars[i];
        if in_str {
            out.push(c);
            if c == '\\' && i + 1 < chars.len() {
                out.push(chars[i + 1]);
                i += 1;
            } else if c == '"' {
                in_str = false;
            }
        } else if c == '"' {
            in_str = true;
            out.push(c);
        } else if c == '/' && chars.get(i + 1) == Some(&'/') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        } else if c == '/' && chars.get(i + 1) == Some(&'*') {
            i += 2;
            while i < chars.len() && !(chars[i] == '*' && chars.get(i + 1) == Some(&'/')) {
                i += 1;
            }
            i += 2;
            continue;
        } else if (c == '}' || c == ']') && trailing_comma(&out) {
            let at = out.iter().rposition(|x| *x == ',').unwrap_or(0);
            out.remove(at);
            out.push(c);
        } else {
            out.push(c);
        }
        i += 1;
    }
    out.into_iter().collect()
}

/// Whether the last non-whitespace char already emitted is a comma (the caller is outside a string).
fn trailing_comma(out: &[char]) -> bool {
    out.iter().rev().find(|c| !c.is_whitespace()) == Some(&',')
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn comments_trailing_commas_and_a_bom_parse() {
        let t = "\u{feff}{\n  // line\n  \"a\": 1, /* block */\n  \"b\": [1, 2,],\n  \"c\": {\"d\": true,},\n}\n";
        assert_eq!(parse(t), Some(json!({"a": 1, "b": [1, 2], "c": {"d": true}})));
    }

    #[test]
    fn comment_markers_and_commas_inside_strings_survive() {
        let t = r#"{"url": "http://x//y", "glob": "/* not a comment */", "tail": "a,]", "paths": {"@/*": ["src/*",]}}"#;
        let v = parse(t).unwrap();
        assert_eq!(v["url"], "http://x//y");
        assert_eq!(v["glob"], "/* not a comment */");
        assert_eq!(v["tail"], "a,]");
        assert_eq!(v["paths"]["@/*"], json!(["src/*"]));
    }

    #[test]
    fn escaped_quotes_do_not_end_a_string() {
        let v = parse(r#"{"a": "say \"hi\" // still string", "b": 1}"#).unwrap();
        assert_eq!(v["a"], "say \"hi\" // still string");
        assert_eq!(v["b"], 1);
    }

    #[test]
    fn unparseable_text_is_none() {
        assert_eq!(parse("{ not json"), None);
        assert_eq!(parse(""), None);
    }
}
