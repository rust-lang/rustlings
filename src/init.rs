use anyhow::{Context, Result, bail};
use crossterm::{
    QueueableCommand,
    style::{Attribute, Color, ResetColor, SetAttribute, SetForegroundColor},
};
use std::{
    fs,
    io::{self, Write},
    path::Path,
    process::{Command, Stdio},
};

use crate::{
    cargo_toml::updated_cargo_toml, dir_initializer::DirInitializer, embedded::EMBEDDED_FILES,
    info_file::InfoFile, term::press_enter_prompt,
};

pub fn shared_init(di: &mut DirInitializer) -> Result<()> {
    di.file("rust-analyzer.toml", RUST_ANALYZER_TOML)?;
    di.dir(".vscode", |di| {
        di.file("settings.json", VS_CODE_SETTINGS_JSON)?;
        di.file("extensions.json", VS_CODE_EXTENSIONS_JSON)?;
        di.dir("extensions", |di| {
            di.dir("rustlings", |di| {
                di.file(
                    "package.json",
                    include_bytes!("../vscode-extension/package.json"),
                )?;
                di.file(
                    "extension.js",
                    include_bytes!("../vscode-extension/extension.js"),
                )
            })
        })
    })?;
    di.dir(".zed", |di| di.file("settings.json", ZED_SETTINGS_JSON))
}

pub fn init() -> Result<()> {
    let rustlings_dir = Path::new("rustlings");
    if rustlings_dir.exists() {
        bail!(RUSTLINGS_DIR_ALREADY_EXISTS_ERR);
    }

    let mut locate_project_output = Command::new("cargo")
        .arg("locate-project")
        .arg("-q")
        .arg("--workspace")
        .arg("--message-format=plain")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .context(
            "Failed to run `cargo locate-project …`\n\
             Did you already install Rust?\n\
             Try running `cargo --version` to diagnose the problem.",
        )?;

    if !Command::new("cargo")
        .arg("clippy")
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .context("Failed to run `cargo clippy --version`")?
        .success()
    {
        bail!(
            "Clippy, the official Rust linter, is missing.\n\
             Please install it first before initializing Rustlings."
        )
    }

    let mut stdout = io::stdout().lock();
    let mut init_git = true;

    if locate_project_output.status.success() {
        if Path::new("exercises").exists() && Path::new("solutions").exists() {
            bail!(IN_INITIALIZED_DIR_ERR);
        }

        // Remove newline
        locate_project_output.stdout.pop();

        let workspace_manifest = String::try_from(locate_project_output.stdout)
            .context("Failed to convert the output of `cargo locate-project …` to a string")?;

        let workspace_manifest_content = fs::read_to_string(&workspace_manifest)
            .with_context(|| format!("Failed to read the file {workspace_manifest}"))?;
        if !workspace_manifest_content.contains("[workspace]")
            && !workspace_manifest_content.contains("workspace.")
        {
            bail!(
                "The current directory is already part of a Cargo project.\n\
                 Please initialize Rustlings in a different directory"
            );
        }

        stdout.write_all(b"This command will create the directory `rustlings/` as a member of this Cargo workspace.\n\
                           Press ENTER to continue ")?;
        press_enter_prompt(&mut stdout)?;

        // Make sure "rustlings" is added to `workspace.members` by making
        // Cargo initialize a new project.
        let status = Command::new("cargo")
            .arg("new")
            .arg("-q")
            .arg("--vcs")
            .arg("none")
            .arg("rustlings")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .status()?;
        if !status.success() {
            bail!(
                "Failed to initialize a new Cargo workspace member.\n\
                 Please initialize Rustlings in a different directory"
            );
        }

        stdout.write_all(b"The directory `rustlings` has been added to `workspace.members` in the `Cargo.toml` file of this Cargo workspace.\n")?;
        fs::remove_dir_all(rustlings_dir)
            .context("Failed to remove the temporary directory `rustlings/`")?;
        init_git = false;
    } else {
        stdout.write_all(b"This command will create the directory `rustlings/` which will contain the exercises.\n\
                           Press ENTER to continue ")?;
        press_enter_prompt(&mut stdout)?;
    }

    let info_file = InfoFile::parse_official()?;
    let mut di = DirInitializer::build(rustlings_dir)?;
    EMBEDDED_FILES.init_exercises_dir(&info_file.exercises, &mut di)?;

    di.dir("solutions", |di| {
        di.file("README.md", include_bytes!("../solutions/README.md"))?;
        for dir in EMBEDDED_FILES.exercise_dirs {
            di.dir(dir.name, |_| Ok(()))?;
        }

        for exercise_info in &info_file.exercises {
            di.with_push(
                exercise_info.dir.context("Official exercise not nested")?,
                |di| di.file(&exercise_info.file_name(), INIT_SOLUTION_FILE),
            )?;
        }
        Ok(())
    })?;

    let current_cargo_toml = include_str!("../dev-Cargo.toml");
    // Skip the first line (comment).
    let newline_ind = current_cargo_toml
        .as_bytes()
        .iter()
        .position(|c| *c == b'\n')
        .context("The embedded `Cargo.toml` is empty or contains only one line")?;
    let current_cargo_toml = current_cargo_toml
        .get(newline_ind + 1..)
        .context("The embedded `Cargo.toml` contains only one line")?;
    let updated_cargo_toml = updated_cargo_toml(&info_file.exercises, current_cargo_toml, b"")
        .context("Failed to generate `Cargo.toml`")?;
    di.file("Cargo.toml", updated_cargo_toml)?;

    di.file(".gitignore", GITIGNORE)?;
    di.file("README.md", README)?;
    shared_init(&mut di)?;

    if init_git {
        let mut dir = di.canonicalize()?;
        dir.pop();

        loop {
            dir.push(".git");
            if dir.exists() {
                break;
            }
            dir.pop();

            dir.push(".jj");
            if dir.exists() {
                break;
            }
            dir.pop();

            if !dir.pop() {
                // Ignore any Git error because Git initialization is not required.
                let _ = Command::new("git")
                    .arg("init")
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
                break;
            }
        }
    }

    stdout.queue(SetForegroundColor(Color::Green))?;
    stdout.write_all("Initialization done ✓".as_bytes())?;
    stdout.queue(ResetColor)?;
    stdout.write_all(b"\n\n")?;

    stdout.queue(SetAttribute(Attribute::Bold))?;
    stdout.write_all(POST_INIT_MSG)?;
    stdout.queue(ResetColor)?;

    Ok(())
}

const INIT_SOLUTION_FILE: &[u8] = b"fn main() {
    // DON'T EDIT THIS SOLUTION FILE!
    // It will be automatically filled after you finish the exercise.
}
";

pub const RUST_ANALYZER_TOML: &[u8] = br#"cargo.targetDir = true
cargo.allTargets = false
check.command = "clippy"
check.allTargets = false
"#;

const VS_CODE_SETTINGS_JSON: &[u8] = br#"{
  "chat.disableAIFeatures": true,
  "rust-analyzer.cargo.targetDir": true,
  "rust-analyzer.cargo.allTargets": false,
  "rust-analyzer.check.command": "clippy",
  "rust-analyzer.check.allTargets": false
}
"#;

const ZED_SETTINGS_JSON: &[u8] = br#"{
  "disable_ai": true,
  "lsp": {
    "rust-analyzer": {
      "initialization_options": {
        "cargo": {
          "targetDir": true,
          "allTargets": false
        },
        "check": {
          "command": "clippy",
          "allTargets": false
        }
      }
    }
  }
}
"#;

const GITIGNORE: &[u8] = b"Cargo.lock
target/
.vscode/
";

const README: &[u8] = b"# Rustlings

This is your space to solve Rustlings exercises.
Simply run `rustlings` in this directory to get started!
Learn more about using Rustlings here:
<https://rustlings.rust-lang.org/usage/>
";

pub const VS_CODE_EXTENSIONS_JSON: &[u8] = br#"{"recommendations":["rust-lang.rust-analyzer"]}"#;

const IN_INITIALIZED_DIR_ERR: &str = "It looks like Rustlings is already initialized in this directory.

If you already initialized Rustlings, run the command `rustlings` for instructions on getting started with the exercises.
Otherwise, please run `rustlings init` again in a different directory.";

const RUSTLINGS_DIR_ALREADY_EXISTS_ERR: &str =
    "A directory with the name `rustlings` already exists in the current directory.
You probably already initialized Rustlings.
Run `cd rustlings`
Then run `rustlings` again";

const POST_INIT_MSG: &[u8] = b"Run `cd rustlings` to go into the generated directory.
Then run `rustlings` to get started.
";
