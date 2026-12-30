use anyhow::Result;
use crossterm::{
    QueueableCommand,
    style::{Attribute, Color, ResetColor, SetAttribute, SetForegroundColor},
};
use std::{
    io::{self, StdoutLock, Write},
    path::MAIN_SEPARATOR_STR,
};

use crate::{
    cmd::CmdRunner,
    dir_initializer::DirInitializer,
    embedded::{EMBEDDED_FILES, InputFile},
    info_file::ExerciseInfo,
    term::{self, CountedWrite, file_path, terminal_file_link, write_ansi},
};

/// The initial capacity of the output buffer.
pub const OUTPUT_CAPACITY: usize = 1 << 14;

pub fn solution_link_line(
    stdout: &mut StdoutLock,
    solution_path: &str,
    emit_file_links: bool,
) -> io::Result<()> {
    stdout.queue(SetAttribute(Attribute::Bold))?;
    stdout.write_all(b"Solution")?;
    stdout.queue(ResetColor)?;
    stdout.write_all(b" for comparison: ")?;
    file_path(stdout, Color::Cyan, |writer| {
        if emit_file_links && let Some(canonical_path) = term::canonicalize(solution_path) {
            terminal_file_link(writer, solution_path, &canonical_path)
        } else {
            writer.stdout().write_all(solution_path.as_bytes())
        }
    })?;
    stdout.write_all(b"\n")
}

// Run an exercise binary and append its output to the `output` buffer.
// Compilation must be done before calling this method.
fn run_bin(
    bin_name: &str,
    cwd: &str,
    mut output: Option<&mut Vec<u8>>,
    cmd_runner: &CmdRunner,
) -> Result<bool> {
    if let Some(output) = output.as_deref_mut() {
        write_ansi(output, SetAttribute(Attribute::Underlined));
        output.extend_from_slice(b"Output");
        write_ansi(output, ResetColor);
        output.push(b'\n');
    }

    let success = cmd_runner.run_debug_bin(bin_name, cwd, output.as_deref_mut())?;

    if let Some(output) = output
        && !success
    {
        // This output is important to show the user that something went wrong.
        // Otherwise, calling something like `exit(1)` in an exercise without further output
        // leaves the user confused about why the exercise isn't done yet.
        write_ansi(output, SetAttribute(Attribute::Bold));
        write_ansi(output, SetForegroundColor(Color::Red));
        output.extend_from_slice(b"The exercise didn't run successfully (nonzero exit code)");
        write_ansi(output, ResetColor);
        output.push(b'\n');
    }

    Ok(success)
}

/// See `info_file::ExerciseInfo`
pub struct Exercise {
    pub info: ExerciseInfo<'static>,
    pub ind: Option<usize>,
    pub embedded_input_files: &'static [InputFile],
    pub file_name: String,
    /// Path of the exercise file starting with the `exercises/` directory.
    pub path: &'static str,
    pub canonical_path: Option<String>,
    pub done: bool,
}

impl Exercise {
    pub fn terminal_file_link<'a>(
        &self,
        writer: &mut impl CountedWrite<'a>,
        emit_file_links: bool,
    ) -> io::Result<()> {
        file_path(writer, Color::Blue, |writer| {
            if emit_file_links && let Some(canonical_path) = self.canonical_path.as_deref() {
                terminal_file_link(writer, self.path, canonical_path)
            } else {
                writer.write_str(self.path)
            }
        })
    }

    // Compile, check and run the exercise or its solution (depending on `bin_name´).
    // The output is written to the `output` buffer after clearing it.
    fn run<const FORCE_STRICT_CLIPPY: bool>(
        &self,
        bin_name: &str,
        mut output: Option<&mut Vec<u8>>,
        cmd_runner: &CmdRunner,
    ) -> Result<bool> {
        if let Some(output) = output.as_deref_mut() {
            output.clear();
        }

        let mut di = DirInitializer::build("exercises")?;
        if let Some(dir) = self.info.dir {
            di.dir(dir, |di| {
                // Input files are already written to disk during `rustlings init`.
                // We repeat it here to ensure an exercise doesn't fail because the
                // input files were deleted or modified in the meantime.
                for InputFile { name, content } in self.embedded_input_files {
                    di.file(name, content)?;
                }

                if let Some(exercise_ind) = self.ind {
                    di.with_push(&self.file_name, |di| {
                        if !di.as_ref().exists() {
                            // The exercise file doesn't exist.
                            // It was either deleted or the user has updated the Rustlings CLI to
                            // a new version with new exercises. Write the exercise file to disk.
                            EMBEDDED_FILES.write_exercise_to_disk(exercise_ind, &self.file_name)?;
                        }
                        Ok(())
                    })?;
                }

                Ok(())
            })?;
        }

        let build_success = cmd_runner
            .cargo("build", bin_name, output.as_deref_mut())
            .run("cargo build …")?;
        if !build_success {
            return Ok(false);
        }

        // Discard the compiler output because it will be shown again by `cargo test` or Clippy.
        if let Some(output) = output.as_deref_mut() {
            output.clear();
        }

        let cwd_buf;
        let cwd = if let Some(dir) = self.info.dir {
            cwd_buf = format!("exercises/{dir}");
            cwd_buf.as_str()
        } else {
            "exercises"
        };

        if self.info.test {
            let output_is_some = output.is_some();
            let mut test_cmd = cmd_runner.cargo("test", bin_name, output.as_deref_mut());
            if output_is_some {
                test_cmd.args(["--", "--color", "always", "--format", "pretty"]);
            }
            let test_success = test_cmd.run("cargo test …")?;
            if !test_success {
                run_bin(bin_name, cwd, output, cmd_runner)?;
                return Ok(false);
            }

            // Discard the compiler output because it will be shown again by Clippy.
            if let Some(output) = output.as_deref_mut() {
                output.clear();
            }
        }

        let mut clippy_cmd = cmd_runner.cargo("clippy", bin_name, output.as_deref_mut());

        // `--profile test` is required to also check code with `#[cfg(test)]`.
        if FORCE_STRICT_CLIPPY || self.info.strict_clippy {
            clippy_cmd.args(["--profile", "test", "--", "-D", "warnings"]);
        } else {
            clippy_cmd.args(["--profile", "test"]);
        }

        let clippy_success = clippy_cmd.run("cargo clippy …")?;
        let run_success = run_bin(bin_name, cwd, output, cmd_runner)?;

        Ok(clippy_success && run_success)
    }

    /// Compile, check and run the exercise.
    /// The output is written to the `output` buffer after clearing it.
    pub fn run_exercise(
        &self,
        output: Option<&mut Vec<u8>>,
        cmd_runner: &CmdRunner,
    ) -> Result<bool> {
        self.run::<false>(self.info.name, output, cmd_runner)
    }

    /// Compile, check and run the exercise's solution.
    /// The output is written to the `output` buffer after clearing it.
    pub fn run_solution(
        &self,
        output: Option<&mut Vec<u8>>,
        cmd_runner: &CmdRunner,
    ) -> Result<bool> {
        let mut bin_name = String::with_capacity(self.info.name.len() + 4);
        bin_name.push_str(self.info.name);
        bin_name.push_str("_sol");

        self.run::<true>(&bin_name, output, cmd_runner)
    }
}

pub fn exercises(
    exercise_infos: Vec<ExerciseInfo<'static>>,
    dir_canonical_path: Option<String>,
    official_exercises: bool,
) -> Vec<Exercise> {
    exercise_infos
        .into_iter()
        .enumerate()
        .map(|(exercise_ind, exercise_info)| {
            let canonical_path = dir_canonical_path.as_deref().map(|dir_canonical_path| {
                let mut canonical_path;
                if let Some(dir) = exercise_info.dir {
                    canonical_path = String::with_capacity(
                        2 + dir_canonical_path.len() + dir.len() + exercise_info.name.len(),
                    );
                    canonical_path.push_str(dir_canonical_path);
                    canonical_path.push_str(MAIN_SEPARATOR_STR);
                    canonical_path.push_str(dir);
                } else {
                    canonical_path = String::with_capacity(
                        1 + dir_canonical_path.len() + exercise_info.name.len(),
                    );
                    canonical_path.push_str(dir_canonical_path);
                }

                canonical_path.push_str(MAIN_SEPARATOR_STR);
                canonical_path.push_str(exercise_info.name);
                canonical_path.push_str(".rs");
                canonical_path
            });
            let embedded_input_files = if official_exercises {
                EMBEDDED_FILES.exercise_files[exercise_ind].input_files
            } else {
                &[]
            };

            Exercise {
                ind: official_exercises.then_some(exercise_ind),
                embedded_input_files,
                file_name: exercise_info.file_name(),
                // LEAKING: For `Editor::open`. The app state is used until the end of the program.
                path: exercise_info.exercise_path().leak(),
                info: exercise_info,
                canonical_path,
                // Updated later when creating `AppState`.
                done: false,
            }
        })
        .collect::<Vec<_>>()
}
