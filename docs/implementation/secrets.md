# Profile secrets (M3-04)

[ADR 0030](../adr/0030-encrypted-secrets-with-age.md) records the decision.
Secrets are optional; everything else works without them.

## Commands

```sh
kirictl secrets keygen [--passphrase] [--json]
kirictl secrets encrypt DEST [--recipient KEY]... [--json]
kirictl secrets status [--json]
kirictl secrets unlock [--json]
kirictl secrets lock [--json]
```

- `keygen` creates your key once and prints its public half.
- `encrypt` reads a secret from its input and writes a new age file. It is
  encrypted to your key and to each `--recipient` public key.
- `status` lists the secrets of the last fetched profile as `locked`,
  `unlocked` or `outdated` (the profile has a newer version).
- `unlock` decrypts them for this login. If one fails, none change.
- `lock` removes them. Logging out does too.

## Adding a secret

In your profile repository, run this, paste the secret and press Enter. It is
not shown:

```sh
read -rs secret; printf %s "$secret" | kirictl secrets encrypt secrets/github-token.age; unset secret
```

For a secret already in a file, use `kirictl secrets encrypt DEST < FILE`.

Do not write a secret into a command: shells save their history. List the new
file in `kirios-profile.json`, commit and push:

```json
"secrets": [{ "name": "github-token", "source": "secrets/github-token.age" }]
```

Then `kirictl sync pull` and `kirictl secrets unlock`. The secret is at
`$XDG_RUNTIME_DIR/kirios/secrets/github-token`, usually
`/run/user/1000/kirios/secrets/github-token`. Point the program at that file.

`secrets` can also be listed under a host, and in either repository. For the
same name, this machine's entry wins over the common one and the private
repository over the shared one.

## The key

`~/.local/share/kirios/age-key.txt`, mode 0600. **Back it up somewhere safe: a
lost key cannot be recovered**, and neither can what was encrypted only to it.

On another machine, copy the file to the same path over a trusted connection.
Alternatively create a second key there and pass its public half as
`--recipient` when encrypting. Never put a key in a profile; it is refused.

If a secret or key leaks, replace the secret itself. Old commits stay readable
to the old key.

## Exit codes

| Exit | Codes |
|---|---|
| 2 | `E_ARGUMENTS` |
| 5 | `E_SECRETS_KEY_MISSING`, `E_SECRETS_KEY`, `E_SECRETS_DECRYPT`, `E_SECRETS_INPUT`, `E_SECRETS_BUSY`, and the codes of [sync.md](sync.md) |
| 8 | `E_SECRETS_KEY_EXISTS`, `E_SECRETS_KEY_UNSAFE`, `E_SECRETS_DESTINATION`, `E_SECRETS_RUNTIME`, `E_SECRETS_UNSAFE` |
| 9 | `E_SECRETS_IO`, `E_SECRETS_ENCRYPT` |

`E_SECRETS_DECRYPT` comes with the names that failed. Profile problems:
`E_PROFILE_SECRET_NAME`, `_SECRET_DUPLICATE`, `_SECRET_PLAINTEXT`.

## Tests

| Layer | Where |
|---|---|
| Keys, recipients, wrong and damaged files, unsafe directories | `crates/kirios-preflight/src/secrets_tests.rs` |
| Manifest rules, exclusion from a stage | `crates/kirios-preflight/src/profile_tests.rs` |
| Exit codes, JSON, no plaintext in output | `tests/cli.rs` |
| Schema | `tests/contracts/test_secrets.py` |
| Login, logout, wrong key, passphrase, leak search | `tests/vm/sync.{nix,py}` |
