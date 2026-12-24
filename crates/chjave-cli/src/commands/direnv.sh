# Chjave for direnv, written by `chjave hook direnv`.
#
# In ~/.config/direnv/direnvrc:       eval "$(chjave hook direnv)"
# In the .envrc of a project:         use chjave
# With another file than .env.chjave: use chjave .env.staging.chjave
#
# The variables of the file are loaded when you enter the project, again
# when the file changes, and removed when you leave. A secret changed in the
# store is read at the next `direnv reload`.
#
# Unlike `chjave run`, which gives the secrets to one program, this leaves
# them in your shell: everything you start from the project can read them.
#
# To approve each change of the file with `direnv allow`, as for the .envrc
# itself (direnv 2.38 or later), write this line before `use chjave`:
#     require_allowed .env.chjave

use_chjave() {
  local __chjave_file="${1:-.env.chjave}" __chjave_lines
  # Even if the file is not there yet: creating it loads it.
  watch_file "$__chjave_file"
  # Kept in memory, through a pipe. No here-document: bash writes those to
  # a temporary file, in clear.
  __chjave_lines="$(command chjave env --env-file "$__chjave_file")" || return 1
  # `export NAME='value'` lines, quoted by chjave: nothing in a value is run.
  eval "$__chjave_lines"
}
