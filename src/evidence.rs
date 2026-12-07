//! `FabricatedTarget` matcher: a `Pkg` or `Path` literal in a row must appear verbatim, as a whole token,
//! in the evidence of the facet the row compiles. Deliberately its own small tokenizer: its boundaries glue `/`, `@`
//! and an internal `:`, which the core tag tokenizer must not. Pure functions; `Design::facet_evidence` supplies the text.
use crate::store::Target;
use std::collections::BTreeSet;

/// Characters that end a token (besides whitespace).
const SEPARATORS: &[char] = &['`', '"', '\'', '(', ')', '[', ']', '{', '}', '<', '>', ',', ';', '!', '?'];

/// The whole-token candidates of an evidence text. `-`, `_`, `.`, `/`, `@` and an internal `:` stay inside a token.
pub struct Evidence {
    /// Tokens with a trailing `.` / `:` run removed (as written, `*` markers kept).
    raw: BTreeSet<String>,
    /// The same tokens with leading and trailing `*` removed too (`*drizzle-orm*` is a Tag marker around a name).
    bare: BTreeSet<String>,
}

fn tokens(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| c.is_whitespace() || SEPARATORS.contains(&c)).map(|t| t.trim_end_matches(['.', ':'])).filter(|t| !t.is_empty())
}

/// `Path` comparison form: a leading `./` and one trailing `/**`, `/*` or `/` dropped.
pub fn norm_path(p: &str) -> &str {
    let p = p.strip_prefix("./").unwrap_or(p);
    ["/**", "/*", "/"].iter().find_map(|s| p.strip_suffix(s)).unwrap_or(p)
}

impl Evidence {
    pub fn new(text: &str) -> Evidence {
        let mut e = Evidence { raw: BTreeSet::new(), bare: BTreeSet::new() };
        for t in tokens(text) {
            e.raw.insert(t.to_string());
            let b = t.trim_matches('*').trim_end_matches(['.', ':']);
            if !b.is_empty() {
                e.bare.insert(b.to_string());
            }
        }
        e
    }

    /// Whether the literal behind `t` is supported. `Comp` and `Tag` targets are never checked.
    pub fn supports(&self, t: &Target) -> bool {
        match t {
            Target::Comp(_) | Target::Tag { .. } => true,
            Target::Pkg(p) => self.raw.contains(p.as_str()) || self.bare.contains(p.as_str()),
            Target::Path(p) => {
                let want = norm_path(p);
                !want.is_empty() && self.raw.iter().chain(&self.bare).any(|c| norm_path(c) == want)
            }
        }
    }

    /// The first `Pkg` or `Path` target not supported, as its kind and literal.
    pub fn first_unsupported<'a>(&self, targets: impl IntoIterator<Item = &'a Target>) -> Option<(&'static str, &'a str)> {
        targets.into_iter().find_map(|t| match t {
            Target::Pkg(p) if !self.supports(t) => Some(("Pkg", p.as_str())),
            Target::Path(p) if !self.supports(t) => Some(("Path", p.as_str())),
            _ => None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design::Design;

    fn pkg(s: &str) -> Target {
        Target::Pkg(s.into())
    }
    fn path(s: &str) -> Target {
        Target::Path(s.into())
    }
    fn ok(evidence: &str, t: &Target) -> bool {
        Evidence::new(evidence).supports(t)
    }

    #[test]
    fn ae2_pkg_accepted_in_backticks_and_rejected_inside_a_longer_word() {
        assert!(ok("Use `drizzle-orm` for queries.", &pkg("drizzle-orm")));
        assert!(!ok("The wizodd library is fine.", &pkg("zod")));
        assert!(!ok("The wizodd library is fine.", &pkg("wizod")));
        assert!(!ok("Nothing relevant here.", &pkg("zod")));
    }

    #[test]
    fn ae2_path_directory_matches_a_glob_in_prose() {
        assert!(ok("Code under src/booking/** is private.", &path("src/booking/")));
        assert!(ok("Code under src/booking/* is private.", &path("src/booking")));
        assert!(ok("Code under src/booking/ is private.", &path("src/booking/**")));
        assert!(ok("Code under src/booking is private.", &path("src/booking/*")));
    }

    #[test]
    fn scoped_namespaced_and_sentence_final_tokens_match() {
        assert!(ok("Depend on @scope/pkg only.", &pkg("@scope/pkg")));
        assert!(ok("Never import node:fs here.", &pkg("node:fs")));
        assert!(ok("Never import node:fs: it is banned.", &pkg("node:fs")));
        assert!(ok("We use drizzle-orm.", &pkg("drizzle-orm")));
        assert!(ok("We use drizzle-orm:", &pkg("drizzle-orm")));
        assert!(ok("Names like my_pkg.sub stay whole.", &pkg("my_pkg.sub")));
        assert!(!ok("Names like my_pkg.sub stay whole.", &pkg("my_pkg")));
        assert!(ok("a, \"zod\"; (zod) [zod] {zod} <zod> zod! zod?", &pkg("zod")));
        assert!(ok("only 'zod'", &pkg("zod")));
    }

    #[test]
    fn a_leading_dot_slash_is_ignored_on_both_sides() {
        assert!(ok("Code in src/x is private.", &path("./src/x")));
        assert!(ok("Code in ./src/x is private.", &path("src/x")));
        assert!(ok("Code in ./src/x/ is private.", &path("./src/x/**")));
    }

    #[test]
    fn tag_markers_around_a_name_are_trimmed() {
        assert!(ok("The *drizzle-orm* layer.", &pkg("drizzle-orm")));
        assert!(ok("The *drizzle-orm*.", &pkg("drizzle-orm")));
        assert!(ok("The **drizzle-orm** layer.", &pkg("drizzle-orm")));
        assert!(ok("Under *src/util* only.", &path("src/util")));
        assert!(!ok("Tags like *drizzle orm* hold two words.", &pkg("drizzle-orm")));
    }

    #[test]
    fn matching_is_case_sensitive_and_whole_token() {
        assert!(!ok("Use `drizzle-orm`.", &pkg("Drizzle-ORM")));
        assert!(!ok("Use `Drizzle-ORM`.", &pkg("drizzle-orm")));
        assert!(!ok("Code in src/booking/index.ts is private.", &path("src/booking")));
        assert!(!ok("Code in src/booking is private.", &path("src/booking/index.ts")));
        assert!(!ok("Code in xsrc/booking is private.", &path("src/booking")));
        assert!(!ok("Code in src/booking-x is private.", &path("src/booking")));
        assert!(!ok("an email a@scope/pkg", &pkg("@scope/pkg")));
    }

    #[test]
    fn comp_and_tag_targets_are_never_checked() {
        assert!(ok("", &Target::Comp("Nowhere".into())));
        assert!(ok("", &Target::Tag { comp: "Nowhere".into(), tag: "nothing".into() }));
    }

    #[test]
    fn degenerate_literals_never_match() {
        assert!(!ok("", &pkg("zod")));
        assert!(!ok("anything", &pkg("")));
        assert!(!ok("anything", &path("")));
        assert!(!ok("src /", &path("/")));
        assert!(!ok("src ./ x", &path("./")));
        assert!(!ok("a b", &pkg("a b")));
        assert!(!ok("src/a src/b", &path("src/a src/b")));
    }

    #[test]
    fn facet_evidence_is_own_prose_fence_body_and_file_imports_only() {
        let alpha = "@beta.sigil from Beta import { import-only-name }\n\ncomponent Alpha {\n  constraints {\n    Alpha keeps `zod` out of its entry.\n    ```ts\n    import { z } from \"fenced-pkg\";\n    ```\n  }\n  logic {\n    Alpha reads sibling-only-pkg elsewhere.\n  }\n}\n";
        let beta = "component Beta {\n  interface {\n    Beta offers an *import-only-name* and uses other-file-pkg.\n  }\n}\n";
        let d = Design::from_sources(&[("alpha.sigil", alpha), ("beta.sigil", beta)]);
        let facet = |comp: &str, contract: &str| d.compiled_facets().find(|f| f.comp == comp && f.contract == contract).expect("facet");
        let text = d.facet_evidence(facet("Alpha", "constraints"));
        let ev = Evidence::new(&text);
        assert!(ev.supports(&pkg("zod")), "own prose: {text}");
        assert!(ev.supports(&pkg("fenced-pkg")), "fence body: {text}");
        assert!(ev.supports(&pkg("import-only-name")), "import selection: {text}");
        assert!(ev.supports(&pkg("@beta.sigil")), "import path: {text}");
        assert!(ev.supports(&pkg("Beta")), "import provider: {text}");
        assert!(!ev.supports(&pkg("sibling-only-pkg")), "a sibling facet never counts: {text}");
        assert!(!ev.supports(&pkg("other-file-pkg")), "another file never counts: {text}");
        // a facet of the imported file has no imports of its own
        assert!(!Evidence::new(&d.facet_evidence(facet("Beta", "interface"))).supports(&pkg("@beta.sigil")));
    }
}
