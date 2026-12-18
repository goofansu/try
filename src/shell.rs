//! How the binary talks to the shell.
//!
//! A process cannot change its parent shell's directory, so the destination
//! is reported on a descriptor the shell function opened for it, and the
//! function itself is printed by `--init`. Both halves of that protocol live
//! here so neither can drift from the other.

use std::fs::File;
use std::io::{self, IsTerminal, Write};
use std::mem::ManuallyDrop;
use std::os::fd::FromRawFd;
use std::path::Path;

use anyhow::{Context, Result, bail};

/// Fish's `command -s` skips the function and finds the underlying binary.
const FISH_INIT: &str = r#"# try shell integration — add to ~/.config/fish/config.fish:
#   try --init fish | source
function try --description "Find, create and jump into projects"
    set -l bin (command -s try)
    if test -z "$bin"
        echo "try: the try binary is not on PATH" >&2
        return 127
    end
    set -l dest (mktemp)
    env TRY_FD=3 $bin $argv 3>$dest
    set -l code $status
    # `string` is a builtin, so reading the destination forks nothing. `cat`
    # would, and the fork is what fails when the directory this shell stands in
    # has been removed underneath it.
    set -l dir (string trim <$dest)
    command rm -f $dest
    if test $code -ne 0
        return $code
    end
    if test -n "$dir" -a -d "$dir"
        # `builtin cd` reaches past a user-redefined cd. The zoxide fish plugin
        # replaces cd with a query function that mishandles the `--` separator.
        builtin cd -- "$dir"
    end
    return 0
end
"#;

pub fn init(shell: &str) -> Result<()> {
    let name = Path::new(shell)
        .file_name()
        .map(|s| s.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if name != "fish" {
        bail!("cannot generate shell integration for {shell:?}; supported: fish");
    }
    print!("{FISH_INIT}");
    Ok(())
}

/// Reports the destination for the shell function to consume.
///
/// It goes to the descriptor named by TRY_FD when the shell function provides
/// one, which keeps it off stdout — otherwise `--path` would look like a
/// directory to jump to rather than something to print. With no TRY_FD there
/// is no shell function listening, so it falls back to stdout and says so.
pub fn report(path: &Path) -> Result<()> {
    match destination() {
        Some(file) => {
            let mut sink = &*file;
            writeln!(sink, "{}", path.display()).context("cannot report the chosen directory")?;
        }
        None => {
            println!("{}", path.display());
            if io::stdout().is_terminal() {
                eprintln!("note: shell integration is not active, so this shell stayed put.");
                eprintln!("      run `try --init fish` to see how to enable it.");
            }
        }
    }
    Ok(())
}

/// Resolves TRY_FD to an open file, or `None` when it is unusable. The handle
/// is never closed: the descriptor belongs to the caller.
fn destination() -> Option<ManuallyDrop<File>> {
    let raw = std::env::var("TRY_FD").ok()?;
    let fd: i32 = raw.trim().parse().ok()?;
    if fd < 0 {
        return None;
    }
    // SAFETY: the descriptor is owned by the caller and wrapped in a
    // ManuallyDrop, so this File never closes it.
    let file = ManuallyDrop::new(unsafe { File::from_raw_fd(fd) });
    file.metadata().ok()?;
    Some(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::os::fd::AsRawFd;

    use crate::testing::{EnvGuard, TempDir};

    #[test]
    fn fish_may_be_given_as_a_path_or_in_capitals() {
        assert!(init("/usr/local/bin/fish").is_ok());
        assert!(init("Fish").is_ok());
    }

    #[test]
    fn report_writes_the_path_to_the_descriptor() {
        let dir = TempDir::new("report");
        let path = dir.join("dest");
        let sink = File::create(&path).unwrap();

        let mut env = EnvGuard::new();
        env.set("TRY_FD", sink.as_raw_fd().to_string());
        report(Path::new("/home/ada/try/redis")).unwrap();
        drop(env);

        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "/home/ada/try/redis\n"
        );
        // The descriptor belongs to the caller, so report must not have closed
        // it: writing again still works.
        drop(sink);
    }

    /// Without the shell function there is no descriptor listening, so the
    /// path goes to stdout instead of being lost.
    #[test]
    fn report_falls_back_to_stdout_without_a_descriptor() {
        let mut env = EnvGuard::new();
        env.remove("TRY_FD");
        assert!(report(Path::new("/home/ada/try/redis")).is_ok());
    }

    #[test]
    fn report_falls_back_when_the_descriptor_is_unusable() {
        for raw in ["", "  ", "not-a-number", "-1", "1024"] {
            let mut env = EnvGuard::new();
            env.set("TRY_FD", raw);
            assert!(report(Path::new("/home/ada/try/redis")).is_ok(), "{raw:?}");
        }
    }

    #[test]
    fn a_descriptor_may_be_written_with_surrounding_space() {
        let dir = TempDir::new("report-space");
        let path = dir.join("dest");
        let sink = File::create(&path).unwrap();

        let mut env = EnvGuard::new();
        env.set("TRY_FD", format!(" {} ", sink.as_raw_fd()));
        report(Path::new("/tmp/x")).unwrap();
        drop(env);

        assert_eq!(std::fs::read_to_string(&path).unwrap(), "/tmp/x\n");
    }
}
