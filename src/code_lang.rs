use std::collections::HashMap;
use std::sync::OnceLock;

use typst_library::text::RawElem;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedCodeLang {
    /// Language token passed to Typst's `raw(lang: ...)` for syntax highlighting.
    pub highlight: Option<String>,
    /// Canonical uppercase language label shown in the code block header.
    pub label: String,
}

struct LangIndex {
    /// Exact lowercase syntax name -> (preferred highlight token, canonical uppercase label)
    by_name: HashMap<String, (String, String)>,
    /// Lowercase file extension -> (preferred highlight token, canonical uppercase label)
    by_ext: HashMap<String, (String, String)>,
}

fn lang_index() -> &'static LangIndex {
    static INDEX: OnceLock<LangIndex> = OnceLock::new();
    INDEX.get_or_init(|| {
        let mut by_name = HashMap::new();
        let mut by_ext = HashMap::new();

        for (raw_name, exts) in RawElem::languages() {
            let Some(label) = normalize_syntax_name(raw_name) else {
                continue;
            };
            let preferred_token = exts
                .first()
                .map(|e| e.to_ascii_lowercase())
                .unwrap_or_else(|| raw_name.to_ascii_lowercase());

            by_name
                .entry(raw_name.to_ascii_lowercase())
                .or_insert_with(|| (preferred_token.clone(), label.clone()));

            for ext in exts {
                // Skip pure numeric extensions like Groff's manpage sections ("1".."9")
                if ext.is_empty() || ext.bytes().all(|b| b.is_ascii_digit()) {
                    continue;
                }
                by_ext
                    .entry(ext.to_ascii_lowercase())
                    .or_insert_with(|| (ext.to_ascii_lowercase(), label.clone()));
            }
        }

        LangIndex { by_name, by_ext }
    })
}

fn normalize_syntax_name(name: &str) -> Option<String> {
    let mapped = match name {
        // Plain text and internal utility syntaxes should not render a language header
        "Plain Text" | "Highlight non-printables" => return None,
        "Bourne Again Shell (bash)" => "BASH",
        "Shell-Unix-Generic" | "commands-builtin-shell-bash" => "SHELL",
        "Batch File" => "BATCH",
        "Comma Separated Values" => "CSV",
        "Assembly (x86_64)" => "ASSEMBLY",
        "HTTP Request and Response" => "HTTP",
        "Protocol Buffer" | "Protocol Buffer (TEXT)" => "PROTOBUF",
        "TypeScriptReact" => "TSX",
        "Java Server Page (JSP)" => "JSP",
        "Graphviz (DOT)" => "GRAPHVIZ",
        "AsciiDoc (Asciidoctor)" => "ASCIIDOC",
        "Fortran (Fixed Form)" | "Fortran (Modern)" => "FORTRAN",
        "Vue Component" => "VUE",
        "Regular Expression"
        | "Regular Expressions (Javascript)"
        | "Regular Expressions (PHP)"
        | "Regular Expressions (Python)" => "REGEX",
        "HTML (ASP)" => "ASP",
        "HTML (Rails)" => "ERB",
        "HTML (EEx)" => "EEX",
        "HTML (Twig)" => "TWIG",
        "HTML (Jinja2)" => "JINJA2",
        "HTML (Erlang)" => "YAWS",
        "HTML (Tcl)" => "TCL",
        "JavaScript (Rails)" => "JAVASCRIPT",
        "SQL (Rails)" => "SQL",
        "JSON (Terraform)" => "JSON",
        "Dockerfile (with bash)" => "DOCKERFILE",
        "Typst (code)" | "Typst (math)" => "TYPST",
        "Ruby Haml" => "HAML",
        "Ruby Slim" => "SLIM",
        "Ruby on Rails" => "RUBY",
        "VimL" => "VIM",
        "Apache Conf" => "APACHE",
        "orgmode" => "ORG",
        "PHP Source" => "PHP",
        other => return Some(other.to_ascii_uppercase()),
    };
    Some(mapped.to_string())
}

/// Resolve a fenced code block language token against Typst's built-in syntax set
/// (plus common Markdown aliases). Returns `None` for plain-text or unrecognized tags
/// so the code block omits its header cleanly.
pub fn resolve(raw_tag: &str) -> Option<ResolvedCodeLang> {
    let key = raw_tag.trim().to_ascii_lowercase();
    if key.is_empty() {
        return None;
    }

    // Explicitly treat plain-text tags as unlabelled
    if matches!(
        key.as_str(),
        "txt" | "text" | "plaintext" | "plain" | "none" | "nohighlight" | "raw"
    ) {
        return None;
    }

    // High-frequency Markdown aliases & disambiguations that either aren't in syntect's
    // extension table or deserve a cleaner label than the parent syntax name.
    let alias: Option<(Option<&str>, &str)> = match key.as_str() {
        "sh" | "shell" | "console" | "shellsession" => Some((Some("sh"), "SHELL")),
        "bash" => Some((Some("bash"), "BASH")),
        "zsh" => Some((Some("zsh"), "ZSH")),
        "ash" => Some((Some("ash"), "ASH")),
        "bat" | "cmd" | "batch" | "dos" => Some((Some("bat"), "BATCH")),
        "ps1" | "pwsh" | "powershell" => Some((None, "POWERSHELL")),
        "cs" | "csharp" | "c#" => Some((Some("cs"), "C#")),
        "fs" | "fsharp" | "f#" => Some((Some("fs"), "F#")),
        "cpp" | "c++" | "cxx" | "cc" => Some((Some("cpp"), "C++")),
        "go" | "golang" => Some((Some("go"), "GO")),
        "js" | "javascript" | "mjs" | "cjs" => Some((Some("js"), "JAVASCRIPT")),
        "jsx" => Some((Some("js"), "JSX")),
        "ts" | "typescript" | "mts" | "cts" => Some((Some("ts"), "TYPESCRIPT")),
        "tsx" => Some((Some("tsx"), "TSX")),
        "py" | "python" | "python3" | "py3" | "pycon" => Some((Some("py"), "PYTHON")),
        "rs" | "rust" => Some((Some("rs"), "RUST")),
        "rb" | "ruby" => Some((Some("rb"), "RUBY")),
        "yml" | "yaml" => Some((Some("yaml"), "YAML")),
        "jsonc" => Some((Some("json"), "JSONC")),
        "json5" => Some((Some("json"), "JSON5")),
        "md" | "markdown" => Some((Some("md"), "MARKDOWN")),
        "docker" | "dockerfile" => Some((Some("dockerfile"), "DOCKERFILE")),
        "objc" | "objective-c" | "objectivec" => Some((Some("m"), "OBJECTIVE-C")),
        "objcpp" | "objective-c++" | "objectivecpp" => Some((Some("mm"), "OBJECTIVE-C++")),
        "asm" | "nasm" | "yasm" | "assembly" | "x86asm" => Some((Some("asm"), "ASSEMBLY")),
        "tsv" => Some((Some("tsv"), "TSV")),
        "hcl" => Some((Some("hcl"), "HCL")),
        "env" | "dotenv" => Some((Some("env"), "DOTENV")),
        "make" | "makefile" => Some((Some("makefile"), "MAKEFILE")),
        "typ" | "typst" | "typc" | "typm" => Some((Some(key.as_str()), "TYPST")),
        "wasm" => Some((None, "WASM")),
        "wat" => Some((None, "WAT")),
        _ => None,
    };

    if let Some((highlight, label)) = alias {
        return Some(ResolvedCodeLang {
            highlight: highlight.map(str::to_string),
            label: label.to_string(),
        });
    }

    let idx = lang_index();
    // Check exact syntax name first (e.g. "sass" -> SASS instead of Ruby Haml's ".sass" ext)
    if let Some((token, label)) = idx.by_name.get(&key) {
        return Some(ResolvedCodeLang {
            highlight: Some(token.clone()),
            label: label.clone(),
        });
    }
    if let Some((token, label)) = idx.by_ext.get(&key) {
        return Some(ResolvedCodeLang {
            highlight: Some(token.clone()),
            label: label.clone(),
        });
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_common_shorteners_and_aliases() {
        let cases = [
            ("rs", Some("rs"), "RUST"),
            ("RUST", Some("rs"), "RUST"),
            ("py", Some("py"), "PYTHON"),
            ("js", Some("js"), "JAVASCRIPT"),
            ("jsx", Some("js"), "JSX"),
            ("ts", Some("ts"), "TYPESCRIPT"),
            ("tsx", Some("tsx"), "TSX"),
            ("cs", Some("cs"), "C#"),
            ("csharp", Some("cs"), "C#"),
            ("fsharp", Some("fs"), "F#"),
            ("cpp", Some("cpp"), "C++"),
            ("golang", Some("go"), "GO"),
            ("sh", Some("sh"), "SHELL"),
            ("bash", Some("bash"), "BASH"),
            ("zsh", Some("zsh"), "ZSH"),
            ("ps1", None, "POWERSHELL"),
            ("pwsh", None, "POWERSHELL"),
            ("yml", Some("yaml"), "YAML"),
            ("md", Some("md"), "MARKDOWN"),
            ("docker", Some("dockerfile"), "DOCKERFILE"),
            ("sass", Some("sass"), "SASS"),
            ("scss", Some("scss"), "SCSS"),
            ("kt", Some("kt"), "KOTLIN"),
            ("hs", Some("hs"), "HASKELL"),
            ("ex", Some("ex"), "ELIXIR"),
            ("tf", Some("tf"), "TERRAFORM"),
            ("gql", Some("gql"), "GRAPHQL"),
            ("sol", Some("sol"), "SOLIDITY"),
            ("proto", Some("proto"), "PROTOBUF"),
            ("http", Some("http"), "HTTP"),
            ("typ", Some("typ"), "TYPST"),
            ("zig", Some("zig"), "ZIG"),
        ];

        for (input, expected_hi, expected_label) in cases {
            let res = resolve(input).unwrap_or_else(|| panic!("expected {input} to resolve"));
            assert_eq!(
                res.highlight.as_deref(),
                expected_hi,
                "highlight for {input}"
            );
            assert_eq!(res.label, expected_label, "label for {input}");
        }
    }

    #[test]
    fn omits_plain_text_numeric_and_unknown_tags() {
        for tag in [
            "",
            "txt",
            "text",
            "plaintext",
            "plain",
            "none",
            "unknownlang",
            "foobar123",
            "1",
            "7",
        ] {
            assert_eq!(resolve(tag), None, "expected {tag:?} to return None");
        }
    }
}
