# The terminal

`chjave` works on the same store as the apps and as `pass`.

## Install it

From the Mac app: *Settings › Terminal & browser*. Without the app, on a Mac or on Linux:

```bash
cargo install --git https://github.com/mindlet-org/chjave chjave-cli
```

## Every day

```bash
chjave                                 # search, then ↵ copies the password
chjave show home/bank                  # an entry, password masked
chjave otp home/bank -c                # copy its 2FA code
chjave add                             # create an entry, step by step
chjave gen --length 32 --no-symbols    # a password, stored nowhere
chjave sync                            # send and receive the changes
```

| | |
| --- | --- |
| **Read** | `show`, `otp`, `ls` |
| **Write** | `add`, `gen`, `edit`, `mv`, `rm` |
| **History** | `log`, `restore` |
| **Files** | `file ls`, `file add`, `file get`, `file rm` |
| **Develop** | `run`, `env`, `hook`: see [Secrets for developers](dev-secrets.md) |
| **Share** | `share`, `space`: see [Spaces](spaces.md) |
| **Sync** | `sync`, `status` |
| **Set up** | `init`, `doctor`, `browser`, `mcp`, `completion` |

`chjave <command> --help` gives examples for each. `chjave doctor` checks what Chjave depends
on, and says how to repair it.

## In a script

`--json` prints JSON, `--no-input` never asks a question, and the exit code says what
happened: `chjave help codes` lists them.

## Completion

`Tab` completes the commands and their options, and finds entries by their letters: `gthb`
gives `home/github`, the most used first, with their 2FA code, variable and expiry beside
them. One line, in the file of your shell:

```bash
eval "$(chjave completion zsh)"      # ~/.zshrc, after compinit
eval "$(chjave completion bash)"     # ~/.bashrc, or ~/.bash_profile on a Mac
chjave completion fish | source      # ~/.config/fish/config.fish
```

The bash of macOS (3.2) is enough. In zsh, it can also be written once in a folder of your
`$fpath`: `chjave completion zsh > ~/.zfunc/_chjave`.
