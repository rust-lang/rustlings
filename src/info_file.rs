use anyhow::{Context, Error, Result, bail};
use serde::Deserialize;
use std::{fs, io::ErrorKind};

use crate::{CURRENT_FORMAT_VERSION, embedded::EMBEDDED_FILES};

/// Deserialized from the `info.toml` file.
#[derive(Deserialize)]
pub struct ExerciseInfo<'a> {
    /// Exercise's unique name.
    pub name: &'a str,
    /// Exercise's directory name inside the `exercises/` directory.
    pub dir: Option<&'a str>,
    /// Run `cargo test` on the exercise.
    #[serde(default = "default_true")]
    pub test: bool,
    /// Deny all Clippy warnings.
    #[serde(default)]
    pub strict_clippy: bool,
    /// Files that are read by the exercise.
    #[serde(default)]
    pub input_files: Vec<&'a str>,
    /// The exercise's hint to be shown to the user on request.
    pub hint: String,
    /// The exercise is already solved. Ignore it when checking that all exercises are unsolved.
    #[serde(default)]
    pub skip_check_unsolved: bool,
}
const fn default_true() -> bool {
    true
}

impl ExerciseInfo<'_> {
    fn path(&self, prefix: &str) -> String {
        // "exercises/".len() == "solutions/".len() == 10
        let mut path = if let Some(dir) = self.dir {
            // 14 = 10 + 1 + 3
            // exercises/ + / + .rs
            let mut path = String::with_capacity(14 + dir.len() + self.name.len());
            path.push_str(prefix);
            path.push_str(dir);
            path.push('/');
            path
        } else {
            // 13 = 10 + 3
            // exercises/ + .rs
            let mut path = String::with_capacity(13 + self.name.len());
            path.push_str(prefix);
            path
        };

        path.push_str(self.name);
        path.push_str(".rs");

        path
    }

    /// Path to the exercise file starting with the `exercises/` directory.
    pub fn exercise_path(&self) -> String {
        self.path("exercises/")
    }

    /// Path to the solution file starting with the `solutions/` directory.
    pub fn sol_path(&self) -> String {
        self.path("solutions/")
    }

    pub fn file_name(&self) -> String {
        let mut file_name = String::with_capacity(self.name.len() + 3);
        file_name.push_str(self.name);
        file_name.push_str(".rs");
        file_name
    }
}

/// The deserialized `info.toml` file.
#[derive(Deserialize)]
pub struct InfoFile {
    /// For possible breaking changes in the future for community exercises.
    pub format_version: u8,
    /// Shown to users when starting with the exercises.
    #[serde(default)]
    pub welcome_message: String,
    /// Shown to users after finishing all exercises.
    #[serde(default)]
    pub final_message: String,
    /// List of all exercises.
    #[serde(borrow)]
    pub exercises: Vec<ExerciseInfo<'static>>,
}

impl InfoFile {
    pub fn parse_official() -> Result<Self> {
        toml::de::from_str(EMBEDDED_FILES.info_file)
            .context("Failed to parse the embedded `info.toml` file")
    }

    /// Official exercises: Parse the embedded `info.toml` file and return true.
    /// Community exercises: Parse the `info.toml` file in the current directory and return false.
    pub fn parse() -> Result<(Self, bool)> {
        // Read a local `info.toml` if it exists.
        match fs::read_to_string("info.toml") {
            Ok(file_content) => {
                // LEAKING: The info file is used until the end of the program.
                let slf = toml::de::from_str::<Self>(file_content.leak())
                    .context("Failed to parse the `info.toml` file")?;

                if slf.exercises.is_empty() {
                    bail!("{NO_EXERCISES_ERR}");
                }

                if slf.format_version > CURRENT_FORMAT_VERSION {
                    bail!(FORMAT_VERSION_HIGHER_ERR);
                }

                Ok((slf, false))
            }
            Err(e) => {
                if e.kind() == ErrorKind::NotFound {
                    return Self::parse_official().map(|slf| (slf, true));
                }

                Err(Error::from(e).context("Failed to read the `info.toml` file"))
            }
        }
    }
}

const NO_EXERCISES_ERR: &str = "There are no exercises yet!
Add at least one exercise before testing.";

const FORMAT_VERSION_HIGHER_ERR: &str =
    "The format version specified in the `info.toml` file is higher than the last one supported.
It is possible that you have an outdated version of Rustlings.
Try to install the latest Rustlings version first.";
