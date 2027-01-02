use anyhow::Result;

use crate::{dir_initializer::DirInitializer, info_file::ExerciseInfo};

/// Contains all embedded files.
pub static EMBEDDED_FILES: EmbeddedFiles = include!(concat!(env!("OUT_DIR"), "/embedded_files.rs"));

// Files related to one exercise.
pub struct ExerciseFiles {
    // The content of the exercise file.
    exercise: &'static [u8],
    // The content of the solution file.
    solution: &'static [u8],
    // Index of the related `ExerciseDir` in `EmbeddedFiles::exercise_dirs`.
    dir_ind: usize,
    // Files that are read by the exercise.
    pub input_files: &'static [InputFile],
}

// Input files that may be read by exercises.
pub struct InputFile {
    pub name: &'static str,
    pub content: &'static str,
}

// A directory in the `exercises/` directory.
pub struct ExerciseDir {
    pub name: &'static str,
    readme: &'static [u8],
}

/// All embedded files.
pub struct EmbeddedFiles {
    /// The content of the `info.toml` file.
    pub info_file: &'static str,
    pub exercise_files: &'static [ExerciseFiles],
    pub exercise_dirs: &'static [ExerciseDir],
}

impl EmbeddedFiles {
    /// Dump all the embedded files of the `exercises/` directory.
    pub fn init_exercises_dir(
        &self,
        exercise_infos: &[ExerciseInfo],
        di: &mut DirInitializer,
    ) -> Result<()> {
        di.dir("exercises", |di| {
            di.file("README.md", include_bytes!("../exercises/README.md"))?;
            for dir in self.exercise_dirs {
                di.dir(dir.name, |di| di.file("README.md", dir.readme))?;
            }

            for (exercise_info, exercise_files) in exercise_infos.iter().zip(self.exercise_files) {
                let dir = &self.exercise_dirs[exercise_files.dir_ind];
                di.with_push(dir.name, |di| {
                    di.file(&exercise_info.file_name(), exercise_files.exercise)?;
                    for InputFile { name, content } in exercise_files.input_files {
                        di.file(name, content)?;
                    }
                    Ok(())
                })?;
            }
            Ok(())
        })
    }

    pub fn write_exercise_to_disk(&self, exercise_ind: usize, file_name: &str) -> Result<()> {
        let exercise_files = &self.exercise_files[exercise_ind];
        let dir = &self.exercise_dirs[exercise_files.dir_ind];

        let mut di = DirInitializer::build("exercises")?;
        di.dir(dir.name, |di| {
            di.file("README.md", dir.readme)?;
            di.file(file_name, exercise_files.exercise)
        })
    }

    /// Write the solution file to disk and return its path.
    pub fn write_solution_to_disk(
        &self,
        exercise_ind: usize,
        exercise_file_name: &str,
    ) -> Result<()> {
        let exercise_files = &self.exercise_files[exercise_ind];
        let dir = &self.exercise_dirs[exercise_files.dir_ind];

        let mut di = DirInitializer::build("solutions")?;
        di.dir(dir.name, |di| {
            di.file(exercise_file_name, exercise_files.solution)
        })?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;

    #[derive(Deserialize)]
    struct ExerciseInfo<'a> {
        dir: &'a str,
    }

    #[derive(Deserialize)]
    struct InfoFile<'a> {
        #[serde(borrow)]
        exercises: Vec<ExerciseInfo<'a>>,
    }

    #[test]
    fn dirs() {
        let exercises = toml::de::from_str::<InfoFile>(EMBEDDED_FILES.info_file)
            .expect("Failed to parse `info.toml`")
            .exercises;

        assert_eq!(exercises.len(), EMBEDDED_FILES.exercise_files.len());

        for (exercise, exercise_files) in exercises.iter().zip(EMBEDDED_FILES.exercise_files) {
            assert_eq!(
                exercise.dir,
                EMBEDDED_FILES.exercise_dirs[exercise_files.dir_ind].name,
            );
        }
    }
}
