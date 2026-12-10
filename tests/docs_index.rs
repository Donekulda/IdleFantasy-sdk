//! Every `.md` under `docs/` is listed in the `index.toml` of its folder, and every listed document, folder and
//! folder index exists. The `index.toml` files are the navigation of the docs (see `docs/CONCEPT.md`); this test
//! keeps them honest. Run on its own with `cargo test --test docs_index`.

#![allow(
    clippy::disallowed_methods,
    reason = "this test reads the docs folder on disk"
)]
#![allow(
    clippy::case_sensitive_file_extension_comparisons,
    reason = "docs file names are lower case by convention"
)]

use std::fs;
use std::path::{Path, PathBuf};

/// The entries of one `index.toml`: `[[documents]] path`, `[[folders]] path` and `[[folders]] index`.
#[derive(Default)]
struct Index {
    documents: Vec<String>,
    folders: Vec<(String, Option<String>)>,
}

fn quoted(line: &str, key: &str) -> Option<String> {
    let rest = line
        .strip_prefix(key)?
        .trim_start()
        .strip_prefix('=')?
        .trim();
    Some(rest.strip_prefix('"')?.split('"').next()?.to_owned())
}

fn parse(text: &str) -> Index {
    #[derive(PartialEq)]
    enum In {
        Other,
        Document,
        Folder,
    }
    let mut index = Index::default();
    let mut at = In::Other;
    for line in text.lines().map(str::trim) {
        match line {
            "[[documents]]" => at = In::Document,
            "[[folders]]" => {
                at = In::Folder;
                index.folders.push((String::new(), None));
            }
            l if l.starts_with('[') => at = In::Other,
            l => match at {
                In::Document => {
                    if let Some(p) = quoted(l, "path") {
                        index.documents.push(p);
                    }
                }
                In::Folder => {
                    let last = index.folders.last_mut().expect("a folder block was opened");
                    if let Some(p) = quoted(l, "path") {
                        last.0 = p;
                    } else if let Some(i) = quoted(l, "index") {
                        last.1 = Some(i);
                    }
                }
                In::Other => {}
            },
        }
    }
    index
}

fn check_folder(dir: &Path, problems: &mut Vec<String>) {
    let index_path = dir.join("index.toml");
    let Ok(text) = fs::read_to_string(&index_path) else {
        problems.push(format!("{}: missing", index_path.display()));
        return;
    };
    let index = parse(&text);
    let at = index_path.display();

    let mut files = Vec::new();
    let mut subdirs = Vec::new();
    for entry in fs::read_dir(dir).expect("read docs folder") {
        let path = entry.expect("read docs entry").path();
        let name = path
            .file_name()
            .expect("file name")
            .to_string_lossy()
            .into_owned();
        if name.starts_with('.') {
            continue; // hidden folders hold tool configuration, not documentation
        }
        if path.is_dir() {
            subdirs.push(name);
        } else if name.ends_with(".md") {
            files.push(name);
        }
    }
    files.sort();
    subdirs.sort();

    for f in &files {
        if !index.documents.contains(f) {
            problems.push(format!("{at}: `{f}` is not listed under [[documents]]"));
        }
    }
    for d in &index.documents {
        if !dir.join(d).is_file() {
            problems.push(format!("{at}: listed document `{d}` does not exist"));
        }
    }
    for s in &subdirs {
        if !index.folders.iter().any(|(p, _)| p == s) {
            problems.push(format!(
                "{at}: folder `{s}` is not listed under [[folders]]"
            ));
        }
    }
    for (p, i) in &index.folders {
        if !dir.join(p).is_dir() {
            problems.push(format!("{at}: listed folder `{p}` does not exist"));
            continue;
        }
        if i.as_ref().is_some_and(|i| !dir.join(i).is_file()) {
            problems.push(format!("{at}: folder index of `{p}` does not exist"));
        }
        check_folder(&dir.join(p), problems);
    }
}

#[test]
fn every_doc_is_listed_in_its_folder_index() {
    let docs = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs");
    let mut problems = Vec::new();
    check_folder(&docs, &mut problems);
    assert!(
        problems.is_empty(),
        "docs index problems:\n{}",
        problems.join("\n")
    );
}
