//! `chjave hook direnv`: what connects Chjave to another tool.
//!
//! It only prints. The person puts the line that reads it where the tool
//! looks, so nothing of theirs is written behind their back, and the hook
//! follows the version of Chjave.

use crate::cli::{HookArgs, HookTool};
use crate::context::Ctx;
use crate::exit::{Exit, Outcome};

/// The function `use chjave` calls in a `.envrc`. direnv reads it with bash,
/// often the 3.2 of macOS.
const DIRENV: &str = include_str!("direnv.sh");

pub fn run(ctx: &Ctx, args: &HookArgs) -> Outcome {
    match args.tool {
        HookTool::Direnv => ctx.out.raw(DIRENV.trim_end()),
    }
    Ok(Exit::Ok)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_direnv_hook_writes_no_file() {
        let code: Vec<&str> = DIRENV
            .lines()
            .filter(|line| !line.trim_start().starts_with('#'))
            .collect();
        // `<<` and `<<<` go through a temporary file in bash.
        assert!(
            !code.iter().any(|line| line.contains(['<', '>'])),
            "{code:?}"
        );
        assert!(code.iter().any(|line| line.contains("watch_file")));
    }
}
