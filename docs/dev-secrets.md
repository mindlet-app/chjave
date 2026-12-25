# Secrets for developers

An API key is an entry like any other, with two more lines that `pass` keeps as they are:

```
sk_test_…
env: STRIPE_SECRET_KEY
expires: 2027-03-01
```

`env:` names the variable the key goes into, `expires:` the day it stops working. Store one
from the command line, or in the window with **New › Dev secret**:

```bash
chjave add mindlet/dev/stripe-test --env STRIPE_SECRET_KEY --expires 2027-03-01
chjave add mindlet/dev/apple-asc --from-file AuthKey_ABC123.p8   # a key file, kept as is
```

A project says what it needs in `.env.chjave`, a file that holds no secret and can be
committed:

```bash
# .env.chjave
STRIPE_SECRET_KEY=chjave://mindlet/dev/stripe-test
DATABASE_USER=chjave://mindlet/dev/postgres#username
ASC_KEY_PATH=chjave://mindlet/dev/apple-asc?file=AuthKey.p8
NODE_ENV=development
```

A reference is `chjave://PATH`, then `#password` (the default), `#username`, `#url`,
`#notes`, `#otp` (the current code) or `#all`. With `?file`, the value is written to a
private file (mode `0600`, in a folder only you can open) and the variable holds its path.

```bash
chjave run -- npm run dev                 # the variables of .env.chjave, for this program only
chjave run --with mindlet/dev -- cargo run   # every entry of a folder that has an env: line
eval "$(chjave env)"                      # the same variables, in this shell
```

A value can use the lines above it, then the environment:

```bash
DB_PASSWORD=chjave://aurore/dev/postgres
DATABASE_URL=postgres://app:${DB_PASSWORD}@${DB_HOST:-localhost}/app
PRICE='${NOT_A_VARIABLE}'                 # single quotes keep the text
```

`chjave run` decrypts what the file names, starts the program with those variables, and
gives back its exit code. Nothing is written to disk, except the `?file` values, removed
as soon as the program ends, ctrl-c included. `chjave env` prints `export` lines in a pipe
and masks the values on a terminal; it refuses `?file`, since nobody would be left to
remove the file.

With [direnv](https://direnv.net), a project loads its secrets when you enter it. Add
`eval "$(chjave hook direnv)"` to `~/.config/direnv/direnvrc`, and `use chjave` to the
`.envrc` of the project. They are never written to disk, but unlike with `chjave run`
they stay in your shell: everything you start from the project can read them. After
changing a secret in the store, run `direnv reload`.

`chjave status` and the menu bar say which keys have expired or will within 30 days,
among those already opened on this Mac. **Settings › General** can also send a reminder,
once a day during the last week.

In the window, **Dev secrets** (`⌘2`) lists them, the ones expiring soonest first: a red
tag once expired, an orange one within 30 days, and their count in the sidebar. `⌘⇧E`
copies `export NAME='value'`, `⌘⇧C` the line for `.env.chjave`. The assistant knows them
too: describe "la clé Stripe de test de Mindlet" and it suggests `mindlet/dev/stripe-test`
with `STRIPE_SECRET_KEY`.
