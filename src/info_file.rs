use anyhow::{Context, Error, Result, bail};
use serde::Deserialize;
use std::{fs, io::ErrorKind};

use crate::{
    embedded::{EMBEDDED_FILES, InputFile},
    exercise::RunnableExercise,
};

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
    // Files that are read by the exercise.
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
    /// Path to the exercise file starting with the `exercises/` directory.
    pub fn path(&self) -> String {
        let mut path = if let Some(dir) = self.dir {
            // 14 = 10 + 1 + 3
            // exercises/ + / + .rs
            let mut path = String::with_capacity(14 + dir.len() + self.name.len());
            path.push_str("exercises/");
            path.push_str(dir);
            path.push('/');
            path
        } else {
            // 13 = 10 + 3
            // exercises/ + .rs
            let mut path = String::with_capacity(13 + self.name.len());
            path.push_str("exercises/");
            path
        };

        path.push_str(self.name);
        path.push_str(".rs");

        path
    }

    pub fn file_name(&self) -> String {
        let mut file_name = String::with_capacity(self.name.len() + 3);
        file_name.push_str(self.name);
        file_name.push_str(".rs");
        file_name
    }
}

impl RunnableExercise for ExerciseInfo<'_> {
    fn name(&self) -> &str {
        self.name
    }

    fn dir(&self) -> Option<&str> {
        self.dir
    }

    fn strict_clippy(&self) -> bool {
        self.strict_clippy
    }

    fn test(&self) -> bool {
        self.test
    }

    fn embedded_input_files(&self) -> &[InputFile] {
        // We don't have the input files embedded for communtiy exercises.
        &[]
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
    /// Official exercises: Parse the embedded `info.toml` file.
    /// Community exercises: Parse the `info.toml` file in the current directory.
    pub fn parse() -> Result<Self> {
        // Read a local `info.toml` if it exists.
        let slf = match fs::read_to_string("info.toml") {
            Ok(file_content) => {
                // LEAKING: The info file is used until the end of the program.
                toml::de::from_str::<Self>(file_content.leak())
                    .context("Failed to parse the `info.toml` file")?
            }
            Err(e) => {
                if e.kind() == ErrorKind::NotFound {
                    return toml::de::from_str(EMBEDDED_FILES.info_file)
                        .context("Failed to parse the embedded `info.toml` file");
                }

                return Err(Error::from(e).context("Failed to read the `info.toml` file"));
            }
        };

        if slf.exercises.is_empty() {
            bail!("{NO_EXERCISES_ERR}");
        }

        Ok(slf)
    }
}

const NO_EXERCISES_ERR: &str = "There are no exercises yet!
Add at least one exercise before testing.";
