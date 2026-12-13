use std::process::Command;

use anyhow::{Ok, Result, bail};
use clap::ValueEnum;

pub enum DocsSettings {
    Online(Lang),
    Offline {
        book: Vec<u8>,
        std: Vec<u8>,
        rust_by_example: Vec<u8>,
    },
}

impl DocsSettings {
    pub fn new(source: DocsSource, lang: Lang) -> Result<Self> {
        match (source, lang) {
            (DocsSource::Online, lang) => Ok(Self::Online(lang)),
            (DocsSource::Offline, Lang::En) => {
                let mut rust_by_example = Command::new("rustup")
                    .args(["docs", "--rust-by-example", "--path"])
                    .output()?
                    .stdout;
                let mut book = Command::new("rustup")
                    .args(["docs", "--book", "--path"])
                    .output()?
                    .stdout;
                let mut std = Command::new("rustup")
                    .args(["docs", "--std", "--path"])
                    .output()?
                    .stdout;

                book.truncate(book.len() - "index.html\n".len());
                std.truncate(std.len() - "index.html\n".len());
                rust_by_example.truncate(book.len() - "index.html\n".len());

                Ok(Self::Offline {
                    book,
                    std,
                    rust_by_example,
                })
            }
            (DocsSource::Offline, _) => bail!("{LANGUAGE_ERROR}"),
        }
    }
}

#[derive(Clone, ValueEnum)]
pub enum Lang {
    En,
    PtBr,
}

impl Lang {
    const _ALL: [Self; 2] = [Self::En, Self::PtBr];

    fn book(&self) -> Option<&str> {
        match self {
            Lang::En => Some("https://doc.rust-lang.org/book/"),
            Lang::PtBr => Some("https://rust-br.github.io/rust-book-pt-br/"),
        }
    }

    fn std(&self) -> Option<&str> {
        match self {
            Lang::En => Some("https://doc.rust-lang.org/std/"),
            Lang::PtBr => None,
        }
    }

    fn rust_by_example(&self) -> Option<&str> {
        match self {
            Lang::En => Some("https://doc.rust-lang.org/rust-by-example/"),
            Lang::PtBr => Some("https://rust-com-exemplos.netlify.app/"),
        }
    }
}

#[derive(PartialEq, Clone, ValueEnum)]
pub enum DocsSource {
    Online,
    Offline,
}

pub fn apply_doc_settings(hint: &str, settings: DocsSettings) -> String {
    match settings {
        DocsSettings::Online(lang) => {
            let mut hint = hint.replace(
                "https://doc.rust-lang.org/book/",
                lang.book().unwrap_or("https://doc.rust-lang.org/book/"),
            );
            hint = hint.replace(
                "https://doc.rust-lang.org/stable/book/",
                lang.book()
                    .unwrap_or("https://doc.rust-lang.org/stable/book/"),
            );
            hint = hint.replace(
                "https://doc.rust-lang.org/std/",
                lang.std().unwrap_or("https://doc.rust-lang.org/std/"),
            );
            hint = hint.replace(
                "https://doc.rust-lang.org/stable/std/",
                lang.std()
                    .unwrap_or("https://doc.rust-lang.org/stable/std/"),
            );
            hint = hint.replace(
                "https://doc.rust-lang.org/rust-by-example/",
                lang.rust_by_example()
                    .unwrap_or("https://doc.rust-lang.org/rust-by-example/"),
            );
            hint
        }
        DocsSettings::Offline {
            book,
            std,
            rust_by_example,
        } => {
            let mut hint = hint.replace(
                "https://doc.rust-lang.org/book/",
                std::str::from_utf8(&book).expect("rustup didn't output a valid sequence of bits"),
            );
            hint = hint.replace(
                "https://doc.rust-lang.org/stable/book/",
                std::str::from_utf8(&book).expect("rustup didn't output a valid sequence of bits"),
            );
            hint = hint.replace(
                "https://doc.rust-lang.org/std/",
                std::str::from_utf8(&std).expect("rustup didn't output a valid sequence of bits"),
            );
            hint = hint.replace(
                "https://doc.rust-lang.org/stable/std/",
                std::str::from_utf8(&std).expect("rustup didn't output a valid sequence of bits"),
            );
            hint = hint.replace(
                "https://doc.rust-lang.org/rust-by-example/",
                std::str::from_utf8(&rust_by_example)
                    .expect("rustup didn't output a valid sequence of bits"),
            );
            hint
        }
    }
}

const LANGUAGE_ERROR: &str =
    "The only language supported offline is english(en), as rustup only ships docs in english.";

#[cfg(test)]
mod tests {
    use std::{thread, time::Duration};

    use super::*;

    #[test]
    fn offline_files_exist() {
        let docs = DocsSettings::new(DocsSource::Offline, Lang::En).unwrap();

        if let DocsSettings::Offline {
            book,
            std,
            rust_by_example,
        } = docs
        {
            let str_book = str::from_utf8(&book).unwrap();
            let str_std = str::from_utf8(&std).unwrap();
            let str_example = str::from_utf8(&rust_by_example).unwrap();

            assert!(
                std::fs::exists(str_book).unwrap(),
                "File does not exist:\n{str_book}"
            );
            assert!(
                std::fs::exists(str_std).unwrap(),
                "File does not exist:\n{str_book}"
            );
            assert!(
                std::fs::exists(str_example).unwrap(),
                "File does not exist:\n{str_book}"
            );
        } else {
            panic!("docs file was online")
        }
    }

    #[test]
    fn online_lang_links_exist() {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(5)))
            .build()
            .new_agent();

        thread::scope(|s| {
            let agent = &agent;
            if agent.head("https://www.google.com").call().is_err() {
                panic!(
                    "This test is intended to only be run when online, as it checks the web for the translations"
                );
            }

            for website in Lang::_ALL
                .iter()
                .flat_map(|l| [l.book(), l.std(), l.rust_by_example()])
                .flatten()
            {
                #[expect(clippy::disallowed_methods, reason = "panicking is expected in tests")]
                s.spawn(move || {
                    if agent.head(website).call().is_err() {
                        panic!("Website {} isn't responding", website);
                    }
                });
            }
        });
    }
}
