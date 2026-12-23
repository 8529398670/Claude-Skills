# 07. Cryptography

## Purpose

Name every primitive the server uses, where, and with which exact parameters,
so a port can read data the templates wrote and the templates can read its
data. One module in each template does all cryptography; nothing else imports a
primitive. This section is the byte-level contract behind `AUTH-*` and `DATA-*`.

## Rules

### Randomness and encodings

- **CRYPTO-1** Every random value (credential ids and secrets, keys, nonces,
  salts, TOTP secrets, recovery codes) MUST come from the operating system's
  CSPRNG directly, with no generator layered on top. A failure to get random
  bytes MUST stop the process rather than continue with weak output.
- **CRYPTO-2** "base64url" in this spec is RFC 4648 section 5 with no padding.
  A random token of `n` bytes is `n` random bytes in base64url (so 12 bytes are
  16 characters, 16 are 22, 24 are 32, 32 are 43).
- **CRYPTO-3** Credential shapes and sizes are in AUTH-2 and DATA-8. The ones
  AUTH-2 does not list: an API key is `<id>.<secret>` with a 12-byte id and a
  32-byte secret, stored as sha256 hex; a webhook secret is `whsec_` followed by
  a 24-byte token; the CSRF token is 24 bytes; the install salt for passwords is
  16 bytes.
- **CRYPTO-4** Anything on an authentication path MUST report a failure rather
  than swallow it: a decrypt that quietly returns the empty string turns a
  tampered cookie into an empty success.

### Hashes and comparison

- **CRYPTO-5** sha256 is used on **random** secrets that are checked on every
  request (sessions, API keys) or that carry 24 or more random bytes (invite
  links, 2FA challenges), and on recovery codes. The input is the UTF-8 bytes of
  the secret **as text** (the base64url string, not the bytes it encodes); the
  output is lowercase hex, 64 characters. It is stored, never the secret.
- **CRYPTO-6** bcrypt is used on secrets a person chose or that are checked once
  per sign-in: the login-link secret, the PIN, and the password digest. Verifying
  accepts any valid bcrypt hash, so hashes from either template, and any cost,
  verify. New hashes MUST use cost 12; the cost is read from the stored hash on
  verify, so older cost-10 hashes keep working. A test build MAY drop the cost.
  bcrypt runs outside any write transaction (DATA-33) and off the request loop.
- **CRYPTO-7** Every comparison of a stored hash or code MUST be constant-time,
  including TOTP codes and recovery-code hashes. Both compare functions return
  early when the lengths differ, so they leak only length, which is not secret
  here. A bcrypt compare is constant-time inside the library.
- **CRYPTO-8** HMAC-SHA256 (hex output) signs webhook deliveries: key is the
  endpoint's secret as UTF-8 (including the `whsec_` prefix), message is
  `<unix seconds>.<body>`, and the header value is
  `t=<unix seconds>,v1=<hex>`. Everything else about delivery is `08-background.md`.

### The secret key

- **CRYPTO-9** `config/secret.key` holds one key: 32 random bytes written as 64
  hexadecimal characters followed by one newline. A reader strips surrounding
  whitespace, then MUST accept exactly 64 hex digits (either case) and refuse
  anything else, including an empty file. An empty file MUST NOT cause a new key
  to be generated, because the data it opened is then unreadable for good.
- **CRYPTO-10** The file sits beside `config.yaml`, wherever that is (a checkout's
  `./config/`, `~/.config/<slug>/` for a portable install, `/app/config/` in the
  container, mounted read-only). It is created exclusively (never overwriting an existing key) with mode
  `0600`, in a directory created `0700` if missing, flushed to disk, and read
  back before the write is reported as done.
- **CRYPTO-11** First-run resolution of the key, in this order:
  1. `secret.key` exists: that is the key.
  2. A `server.secret_key` in `config.yaml` (written before `secret.key`
     existed) and no `secret.key`: write it to `secret.key` (read back first),
     then remove the config line. If both exist and differ, stop: which one
     encrypted the data is not something to guess.
  3. Neither, and no database file: generate a new key and write it.
  4. Neither, but a database exists: stop and say to restore `secret.key`.
  5. In the container nothing is written: it stops and says what the host must
     do (`docker/run.sh` mounts the key and does the move).
- **CRYPTO-12** A `secret.key` whose mode has any group-write or any other bit
  set (mask `0o027`) MUST produce a warning, not a stop. Group read is allowed,
  since the container's user reads the mounted file that way. `config.yaml`
  writable by every user warns likewise. Not checked on Windows.

### Sealing

- **CRYPTO-13** Sealing is XChaCha20-Poly1305 (the IETF construction with a
  24-byte nonce). A fresh random 24-byte nonce is drawn for every value.
- **CRYPTO-14** A **sealed value** is the bytes `nonce(24) || ciphertext ||
  tag(16)`, where the ciphertext is as long as the plaintext. Nothing else is
  stored: no version byte, no length, no key id. The minimum length is 40 bytes.
- **CRYPTO-15** A sealed value takes an **associated data** (the "bound"), which
  is authenticated but not stored. Opening with a different bound, key or any
  changed byte MUST fail with one "malformed or tampered" error and MUST NOT
  return partial plaintext. An absent bound is the empty string.
- **CRYPTO-16** Text forms of a sealed value are base64url of the sealed bytes
  (CRYPTO-2): the session cookie, `totp_secret`/`totp_pending`, `webhooks.secret`
  and `files.key`. A record value in a database is the raw sealed bytes, with no
  text encoding. An activity-log line is the sealed bytes in **standard** base64
  (with padding), one per line, ended by `\n`; a line starting with `{` is an
  unsealed entry, and a reader accepts both forms.
  Decoding MUST be strict: a character outside the alphabet is an error.
- **CRYPTO-17** Plaintexts: a record is its JSON, UTF-8 (DATA-26); the cookie is
  the session credential `<id>.<secret>`; a TOTP secret is its base32 text; a
  webhook secret is its `whsec_...` text; a file key is the 64-character hex text
  of a fresh random 32-byte key; a log line is the entry's JSON, UTF-8.

### Subkeys

- **CRYPTO-18** Nothing seals with `secret.key` itself. Each **purpose** has its
  own key, derived from `secret.key`, so a value sealed for one never opens as
  another. A key that is not 64 hex digits MUST derive nothing, and every
  sealing function MUST then refuse.
- **CRYPTO-19** The derivation is keyed BLAKE2b with a 32-byte digest: the
  BLAKE2b key is the 32 raw bytes of `secret.key`; the message is the ASCII text
  `webserver subkey v1: ` (with the single trailing space) followed by the purpose
  name; no salt, no personalization. The subkey is the 32-byte output written as 64
  lowercase hex characters, and is used wherever a "key" is taken (CRYPTO-20).
  Vector (both templates test it): with `secret.key` bytes `00 01 02 ... 1f`,
  purpose `db` gives
  `5e724771cefe68145ad1684f85845a31bd5bf8cdeb61a78bd6a1bde0656139fd`.
- **CRYPTO-20** The purposes, and what each seals:

  | Purpose | Seals | Bound (associated data) |
  |---|---|---|
  | `db` | every record value (`02-data-model.md`), when `server.encrypt_at_rest` is on | bucket, byte `0x00`, key, concatenated (DATA-26) |
  | `logs` | every activity-log line, when `encrypt_at_rest` is on | none |
  | `cookie` | the session cookie | none |
  | `totp` | `users.totp_secret`, `users.totp_pending` | none |
  | `files` | `files.key`, the file's own key | none |
  | `webhooks` | `webhooks.secret` | none |
  | `instance:<iid>` | not a seal: the root key of instance `iid`, from which that instance's `db`, `files`, `totp`, `webhooks` and `logs` subkeys are derived in turn (INST-11) | |
  | `fake-salt` | the stand-in password salt for an unknown scope (INST-17) | none |

  A purpose not in this list MUST NOT be invented without adding it here and to
  the rotation list (CRYPTO-26, CRYPTO-27).
- **CRYPTO-21** A file's content is sealed with the file's **own** random key
  (`files.key` unsealed, 64 hex characters), not a subkey. The file is cut into
  pieces of 786 432 bytes (768 KiB, the constant `FileChunkBytes` / `FILE_CHUNK_BYTES`, not a config key); each piece
  is a sealed value (CRYPTO-14) bound to the ASCII text `<file id>|<piece index
  from 0>|<number of pieces>`, so a piece cannot move, be swapped with another
  file's, or be dropped from the end. Every piece but the last is full, so piece
  `i` begins at byte `i * (786 432 + 40)` of the stored file. Detail: `06-files.md`.
- **CRYPTO-22** The server holds the key in memory for its life and does not
  re-read `secret.key` while running, which is why a rotation needs it stopped.
  The cookie key follows the key, so a rotation signs everyone out (CRYPTO-26).
- **CRYPTO-23** Reading what was written before subkeys existed: a `totp`,
  `files` or `webhooks` field and an activity-log line are tried with the
  purpose subkey, and on failure with `secret.key` itself (no bound); a database
  with no sealing marker is read entirely with `secret.key` itself and no bound
  (DATA-30). Everything is written the new way.

### Key identity

- **CRYPTO-24** A key's **fingerprint** is the first 16 hex characters of the
  sha256 of `key-fingerprint-v1:` followed by the key's 64-character text as it
  stands in the file. A backup's manifest carries it so a restore can say which
  key it needs. The prefix keeps it from matching any other use of the key.

### Key rotation

- **CRYPTO-25** Rotation (`manage rotate-key`) moves a deployment to a new
  random key with the server **stopped**. It MUST refuse if the new key equals the
  current one, and MUST refuse to make its own key where `secret.key` is read-only
  (the container), where the host script supplies a new key file.
- **CRYPTO-26** Rotation re-seals, with the new key and new subkeys:

  | What | When | How |
  |---|---|---|
  | every database record | `encrypt_at_rest` on | open with old `db` subkey and bound, seal with new |
  | `users.totp_secret`, `users.totp_pending`; `webhooks.secret`; `files.key` | always (also with `encrypt_at_rest` off) | open with the old purpose subkey, else the old key itself; seal with the new purpose subkey; other fields untouched |
  | every activity-log line, gzipped days included | `encrypt_at_rest` on | each day file rewritten line by line |

  It MUST NOT change: backups (each keeps the key it was made with, which is why
  the old key is retired and kept), and uploaded file bytes (each file has its own
  key, and only the sealed `files.key` field moves). Every browser session
  stops working because the cookie key changed (the session records stay); all
  users sign in again. The stored schema version is unchanged.
- **CRYPTO-27** A field that holds a recoverable secret and is sealed on its own
  MUST be on the rewrite list in DATA-29, or it is lost at the next rotation. A
  new purpose MUST also be added to the table in CRYPTO-20.
- **CRYPTO-28** The order that makes it safe to stop at any point:
  1. Staging, in `<app_dir>/.rotate/` (mode `0700`), on copies only: the database
     is copied, re-sealed in one transaction, and read back in full with the
     new key; the logs are re-sealed into `.rotate/logs/`. A failure here
     removes the staging directory and changes nothing.
  2. Check the server is still stopped. Write the new key as
     `secret.key.next` (unless the caller supplied a key file).
  3. Create the marker file `.rotate/pending` exclusively, mode `0600`, after
     syncing the directory. **This is the point of no return.**
  4. Move the staged database and log files over the live ones. A file already
     moved is simply not there, so this can be repeated.
  5. Write the old key to `secret.key.retired-<UTC YYYYMMDD-HHMMSS>` (mode `0600`,
     never overwriting), rename `secret.key.next` over `secret.key`, remove the
     marker, then the staging directory.
- **CRYPTO-29** After step 3, anything that starts and finds the marker (the next
  `manage` command or the server) MUST finish steps 4 and 5 before it reads the
  key. In the container `secret.key` cannot be written, so the server there
  refuses to start until `docker/rotate-key.sh` has finished the swap on the host.
  Only the marker counts: staging without it was never committed, is removed by
  the next start or rotation, and MUST NOT stop either.
- **CRYPTO-30** `docker/rotate-key.sh --yes` on the host: stop the container;
  create the new key as `secret.key.next` if no rotation is pending; stream it to
  `manage rotate-key -yes -new-key-file` in a throwaway container (the key goes
  in over stdin to a tmpfs, never into the data directory); on success retire
  `secret.key` as `secret.key.retired-<UTC stamp>` (mode `0600`), rename the new
  key in (built beside it and renamed, so a stop cannot leave half a key, taking
  the old file's owner, group and mode), remove `.rotate`, restart. Running it
  again after an interruption finishes the same rotation. For that,
  `manage rotate-key` given a key file MUST carry on a pending rotation to that
  same key instead of refusing it or finishing it first, also when `secret.key`
  is already the new key; a different key is refused, naming the pending one's
  fingerprint.

### TOTP and recovery codes (feature `two_factor`)

- **CRYPTO-31** TOTP is RFC 6238 with HMAC-SHA1, 6 digits, 30-second step. These
  are fixed, because authenticator apps use them whatever a provisioning URI asks.
  The secret is 20 random bytes as base32 (RFC 4648 section 6, upper-case, no
  padding needed: 32 characters). Code for step `s` is the dynamic truncation of
  `HMAC-SHA1(base32-decoded secret, s as 8 bytes big-endian)`, as 6 decimal
  digits zero-padded. A step is `floor(unix seconds / 30)`.
- **CRYPTO-32** Accepted steps are the current one and one either side. A step
  at or before the last one stored (`users.totp_last_step`) is refused, which makes
  each code single-use. The comparison is constant-time.
- **CRYPTO-33** A recovery code is 10 random bytes as base32 (16 characters),
  shown as four groups of four joined by `-`. It is checked after normalization:
  upper-cased, keeping only letters and digits; the sha256 hex of that is stored.
- **CRYPTO-34** Browser-side password hashing (PBKDF2) is not server cryptography;
  see AUTH-40. The server bcrypts the digest it is given.

### Primitives shipped but unused by the base template

- **CRYPTO-35** The cryptography module also offers, for an app's own use:
  NaCl secretbox (XSalsa20-Poly1305, stored as `nonce(24) || box`, base64url) and
  X25519 key exchange with a helper that seals a message under the shared secret
  with the XChaCha form above. Go also ships Kyber-1024. None of these is wired
  into any route, and none uses subkeys. An app MUST add any new use to the tables
  above.

## Wire formats

| Value | Bytes on the wire |
|---|---|
| sealed value | `nonce(24)`, then `ciphertext` (same length as the plaintext), then `tag(16)` |
| session cookie value | base64url(sealed value of `<id>.<secret>`, key = `cookie` subkey, no bound) |
| database record (sealing on) | the sealed value, raw; key = `db` subkey; bound = bucket, `0x00`, key |
| sealed field in a record | base64url(sealed value); key = purpose subkey; no bound |
| log line (sealing on) | standard-base64(sealed value) + `\n`; key = `logs` subkey; no bound |
| file piece on disk | sealed value; key = the file's key; bound = `<id>` `|` `<i>` `|` `<n>` as text |
| `secret.key` | 64 hex characters, `\n` |
| webhook signature header | `t=<unix seconds>,v1=<64 hex>` |

The subkey derivation has a test vector in Go `server/encryption/subkey_test.go`, listed in `13-conformance.md`. There is no shared seal/open vector yet (see `OPEN-QUESTIONS.md`).

## State and flows

Sealing for the database is DATA-26; the order of rotation is CRYPTO-28:

```
stage on copies (.rotate/) --> prove it reads back --> new key to secret.key.next
        --> marker .rotate/pending  (point of no return)
        --> move data over live files --> retire old key, rename .next over secret.key
        --> clear marker, remove .rotate
anything that finds the marker finishes forward before reading the key
```

Records involved: every bucket (re-sealed), `users`, `webhooks`, `files`
(single-sealed fields). Files on disk: `secret.key`, `secret.key.next`,
`secret.key.retired-<stamp>`, `.rotate/`.

## Implementation notes

| | Go | Python |
|---|---|---|
| Module | `server/encryption/encryption.go` | `app/core/encryption.py` |
| Randomness | `crypto/rand` (panics if unavailable) | `secrets` |
| base64url token | `base64.RawURLEncoding` over `n` random bytes | `secrets.token_urlsafe(n)` (same output) |
| AEAD | `chacha20poly1305.NewX`, nonce prepended by `Seal(nonce, nonce, ...)` | libsodium `crypto_aead_xchacha20poly1305_ietf_*` through PyNaCl; nonce prepended by hand; input shorter than 40 bytes raises the tamper error |
| Subkey | `blake2b.New256(key)` over the message | `hashlib.blake2b(message, key=key, digest_size=32)` |
| bcrypt library and cost | `golang.org/x/crypto/bcrypt`, cost 12 (`bcryptCost`); `$2a$` prefix; tests drop to the minimum through `encryption.UseCheapBcryptForTests()` | `bcrypt` 5.0.0, `gensalt()` default cost 12; `$2b$` prefix |
| Constant-time compare | `crypto/subtle.ConstantTimeCompare` | `hmac.compare_digest` |
| TOTP | `server/encryption` (`TOTPCode`, `TOTPMatch`) | `app/core/encryption.py` (`totp_code`, `totp_match`), fenced `two_factor` |
| Uploaded-file key | `GenerateKeyHex` | `config_secret.generate_secret` (same 64-hex form) |
| Cookie code | `server/security/security.go` | `app/core/security.py` |
| Single-sealed fields | `rekeyFields`, `models.RekeyRecord` (`server/models/rekey.go`) | `SEALED_FIELDS`, `sealed.rekey_record` (`app/models/sealed.py`) |
| Rotation driver | `server/rotate/rotate.go` | `app/core/rotate.py` |
| Key file and marker helpers | `server/config/secret.go` | `app/core/config_secret.py` |
| Staging the database | file copy of a stopped database, then `db.Rekey`, then `db.CheckFile` | `VACUUM INTO` (takes in `-wal`), then `db.rekey`, then `db.check_file` |
| Finishing the data move | renames; no `-wal` files exist | removes `-wal` and `-shm` of the live database first, then renames (a leftover log replayed onto the new file would corrupt it) |
| Stop check | bolt file lock (`db.Exclusive`) | `server_lock` |
| Container rotation | `docker/rotate-key.sh` calling `/app/server manage rotate-key -yes -new-key-file` | `docker/rotate-key.sh` calling `python -m app manage rotate-key --yes --new-key-file` |
| Kyber | shipped (`kyber-k2so`) | not shipped (no maintained library with Alpine wheels) |
| Key file permission warning | `permissionWarning` in `server/config/config.go` | `permission_warning` in `app/core/config.py` |

## Why

- **Why `<id>.<secret>`, and sha256 for random secrets but bcrypt for chosen
  ones (CRYPTO-5, CRYPTO-6):** `03-auth.md`, "Why credentials are shaped
  `<id>.<secret>`". Comparisons are constant-time (CRYPTO-7) so the check does not
  leak, via timing, how many leading characters matched.
- **Two deliberate rules (CRYPTO-1, CRYPTO-4).** Random bytes come straight from
  the operating system's CSPRNG: a hand-rolled generator layered over a CSPRNG
  cannot be stronger than the CSPRNG, only harder to review. Anything on an auth
  path returns an error rather than swallowing it: a decrypt that quietly
  returns `""` turns a tampered cookie into an empty-but-successful value, which
  is how a subtle bug becomes an auth bypass.
- **Why one module holds the primitives.** Nothing else in the project uses a
  crypto primitive directly, which is what makes "how does this app handle
  secrets" a one-file question.
- **Why the unused primitives ship (CRYPTO-35).** The login flow needs no key
  exchange at all: a session cookie is an opaque database reference. They are
  there for what apps built on the template do grow: handing a browser or a peer
  service a public key, or end-to-end encrypting message payloads. Pairing Kyber
  with X25519 gives the usual hybrid, where an attacker recording traffic now
  against a future quantum computer still has to break both.
- **What cookie encryption does and does not do (CRYPTO-20, AUTH-6).** It is not
  what makes a session unforgeable; the database lookup is. It means the cookie
  is opaque to anyone reading a browser profile or a proxy log, and that a
  tampered cookie fails to open before it ever reaches the lookup. It does not
  stop replay: a copied cookie is still a working bearer credential until the
  session ends. What ends it is logging out, the session expiring, the account
  being disabled, or revoke access, each of which deletes the server-side row the
  cookie points at.
- **The cost of at-rest encryption (DATA-26).** Lose the key and the database is
  unreadable. There is no recovery. State this plainly to whoever deploys the
  app. Turn it off (`server.encrypt_at_rest: false`) when operational simplicity
  beats at-rest confidentiality: the data is not sensitive, or disk encryption
  already covers it. Decide before there is data, because switching an existing
  database either way makes its records unreadable until switched back. Sealing
  happens in the store, so models never think about it and no future model can
  forget to.
- **Why the key is not in `config.yaml` (CRYPTO-9, CRYPTO-10).** That is what lets
  `config.yaml` be edited while the server runs, and be writable inside the
  container, without either path touching the key.
- **Why a missing key stops the server (CRYPTO-11, CFG-45).** It refuses to start
  with a malformed key, or a missing one once a database exists, rather than
  continuing or generating a new one, because the alternative failure shows up
  only later, when every record has already become unreadable. A wrong key then
  fails loudly on the first read with a message that names the cause. Two
  different keys stop it cold.
- **Why a record is bound to its place (CRYPTO-15, CRYPTO-20).** A value sealed
  for one purpose never opens as another: a cookie is not a log line. A record is
  also sealed to where it sits, with the bucket and key as associated data.
  Someone who can write the database file but has no `secret.key` (a backup, a
  restore pipeline, shared storage) used to be able to copy the owner's `users`
  record over another account's, and that account's cookie then passed the owner
  check. Now a moved record fails to open. They can still delete records, or put
  back an older copy of the same one.
- **Databases and logs from before subkeys (CRYPTO-23).** A database sealed the
  old way (no sealing marker) is brought up to date the first time this version
  opens it, in one transaction, with the file before kept as
  `app.db.before-reseal-<time>`. Re-keying reads either way and writes the new
  way, so rotating the key and restoring an old backup do the same. Log lines
  written before subkeys still read, with `secret.key` itself; the next rotation
  re-seals them (CRYPTO-26).
- **Why rotation stages first and then flips one marker (CRYPTO-28).** The key
  does four jobs, and each needs something different: records are re-encrypted,
  the two-factor secrets (sealed a second time inside the user record) are
  re-encrypted always, every log line is rewritten, and session cookies, sealed
  with the key and held by browsers, simply stop working. The data and
  `secret.key` cannot change at the same instant, so everything is staged and
  proved first while the live files stay as they are. Failing there changes
  nothing. Then one marker file decides it, and the rest is renames that
  anything can repeat: the next `manage` command or server start finishes the job
  before it reads the key. So at every moment there is one way forward, and the
  key and the data end up matching. The server has to be stopped, because it
  holds the old key in memory and would go on writing with it.
- **`secret.key` beside the database is a trade (CFG-43).** Where the app made its
  own `config.yaml` in `~/.config/<slug>/` (a portable binary, or a run outside
  Docker), `secret.key` sits beside the database, so at-rest encryption protects a
  database that leaks *on its own* -- a stray copy, a backup that captured only the
  database file -- but not someone who takes the whole directory. Docker keeps them
  apart: `secret.key` stays in the project's `config/` and is mounted separately
  from the data directory, so a leaked backup of `./data` is not enough to read it.
  Outside Docker the same separation comes from keeping `config/` in the project,
  or setting `server.app_dir` somewhere other than the directory holding it.
- **After a real leak, rotating is the first step, not the only one (CRYPTO-26).**
  The leaked key no longer reads what is on disk from now on, but nothing it
  protected changes. If the database leaked with it, assume the contents are
  known: two-factor secrets, password hashes and everything else. So also revoke
  API keys and sessions (`manage revoke-access`), have people reset two-factor, and
  treat every backup and copy made under the old key as still readable by whoever
  holds it.
- **The retired key (CRYPTO-28).** The old key stays as
  `secret.key.retired-<time>` (mode 0600) beside the new one, because backups made
  before the rotation need it. Delete it once those backups no longer matter, and
  do not store it with them.
