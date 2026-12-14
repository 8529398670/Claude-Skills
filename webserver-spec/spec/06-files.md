# 06. Files

## Purpose

Feature `files` (switch `files.enabled`). Signed-in accounts and their API keys
upload, list, download, rename, delete and restore files; admins can reach
everyone's. A file arrives as a series of small ordinary requests, is encrypted
as it arrives with a key of its own, and never touches disk in the clear. The
server never serves a file as anything but an opaque attachment.

## Rules

### Starting an upload

- **FILE-1** A file is uploaded in three steps, so that every request stays
  under `server.body_limit_bytes`: `POST /api/files` (start), one
  `POST /api/files/{file_id}/chunks/{index}` per piece, then
  `POST /api/files/{file_id}/finish`. No route raises the body limit, and no
  multipart body is accepted.
- **FILE-2** Start takes `name`, `size` (bytes, 0 or more) and optionally
  `type`. The name is cleaned before anything else: only what follows the last
  `/` or `\` is kept, control characters and U+FFFD are removed, and the result
  is trimmed. The cleaned name MUST be 1-255 bytes (UTF-8) and `type` at most
  127 bytes, or the answer is 400 `a file needs a name and a size`. `type` is
  stored as given, shown in lists, and never served (FILE-27).
- **FILE-3** A `size` over `files.max_file_bytes` (100 MiB) is refused with 409
  `file_too_large`. A start that would take the account past
  `files.quota_bytes_per_user` (1 GiB) is refused with 409 `file_quota` (FILE-22).
  Both messages are codes that the page words from `language.yaml`.
- **FILE-4** The reply is 201 with schema `File` plus `chunk_bytes`. The file's
  `id` is 12 random bytes, base64url without padding. `state` is `uploading`,
  `chunks` is `ceil(size / chunk_bytes)` (0 for an empty file) and `received`
  is 0.
- **FILE-5** The piece size is the constant 768 KiB (786 432 bytes). It is not a
  config key: it sits under the 1 MiB body limit on purpose, and config
  validation MUST refuse a `server.body_limit_bytes` below it while
  `files.enabled` is on. Every piece but the last is exactly `chunk_bytes`; the
  last is `size - (chunks - 1) * chunk_bytes`, which is a full piece when `size`
  is an exact multiple.

### Pieces, resume, finish

- **FILE-6** A piece is `POST /api/files/{file_id}/chunks/{index}` with the raw
  bytes as the body (`Content-Type: application/octet-stream`). A browser
  session sends its CSRF token in the `X-CSRF-Token` header, because the body
  cannot carry it; an API key sends none (see `05-http.md`).
- **FILE-7** Pieces MUST arrive in order from index 0. The checks run in this
  order, after the per-upload lock of FILE-9:
  1. the file is the caller's and not deleted, else 404 `no such file`;
  2. the file is still `uploading` and `index` equals `received`, else 409
     `that is not the next piece` carrying `received`;
  3. `index` is below `chunks`, else 400 `bad piece number`;
  4. the body is exactly the length FILE-5 gives for that index, else 400
     `that piece is the wrong size`;
  5. the pieces before it are on disk (see FILE-13), else 404 `upload_lost`.
  Success answers `{"received": index + 1}`.
- **FILE-8** Resuming is doing what the server says: `GET /api/files/{file_id}`
  answers the file with `received`, the next index to send. A retry of a piece
  that did arrive gets the FILE-7 step 2 answer, whose `received` tells the
  client where to go on. A client MUST NOT trust a count of its own.
- **FILE-9** At most one request at a time may write a given upload (pieces and
  finish share the lock). A second concurrent request is answered 409
  `another request is writing this upload`. The lock is in process memory,
  because the server is one process.
- **FILE-10** `POST .../finish` seals the upload. It is idempotent: on a file
  already `ready` it answers the file again. With `received != chunks` it
  answers 409 `some of the file has not arrived` carrying `received`. It checks
  that the bytes on disk are exactly `size + chunks * 40` long (FILE-12); if
  they are not, or are gone, the answer is 404 `upload_lost`. Otherwise the
  data file is moved into place (FILE-14), the record becomes `ready`, an
  activity entry `file uploaded` (kind `admin`, detail `file_id`, `size`) is
  written, and the webhook event `file.uploaded` is queued (`08-background.md`).
- **FILE-11** A finish repeated after a crash between the move and the record
  update MUST succeed: it finds the data already in its final place and goes on
  to mark the record.

### Encryption and disk layout

- **FILE-12** Each file has its own random key: 32 random bytes, kept as 64 hex
  characters. The key is stored in the record's `key` field sealed with the
  `files` subkey of `secret.key` (XChaCha20-Poly1305, no additional data,
  `nonce(24) || ciphertext || tag(16)`, base64url without padding; subkeys and
  sealing are `07-crypto.md`). The sealed key is always sealed, whatever
  `server.encrypt_at_rest` says, and MUST NOT appear in any reply. Rotating
  `secret.key` rewrites only that field; no file data is rewritten.
- **FILE-13** Each piece is sealed on its own with XChaCha20-Poly1305 under the
  file's key, a fresh random 24-byte nonce, and the additional data
  `<file_id>|<index>|<chunks>` (ASCII decimals). A sealed piece is
  `nonce(24) || ciphertext || tag(16)`, so it is 40 bytes longer than its
  plaintext. Pieces are written back to back with no header or index: piece `i`
  starts at `i * (chunk_bytes + 40)`. A piece is written at that offset, the
  file is truncated just after it, and the file is synced to disk before the
  record's `received` moves, so a retry after a crash simply writes it again.
  Writing a piece whose offset lies beyond the end of the data file (the
  earlier pieces are gone, as after a restore) MUST fail as `upload_lost`
  rather than leave a hole.
- **FILE-14** Directory layout under the app dir (created 0700, files 0600):

  | Path | Holds |
  |---|---|
  | `uploads/<file_id>` | an upload still arriving. Outside `storage/`, so backups skip it. |
  | `storage/files/<file_id>` | a finished file. Finished files never change. |

  Client-supplied names never reach a path: paths use the id only. Finish
  renames `uploads/<file_id>` to `storage/files/<file_id>`; for an empty file it
  first creates the zero-length data file.
- **FILE-15** The authenticated additional data of FILE-13 means a piece that is
  moved, swapped with another file's, or cut off the end fails to open. A
  download MUST open each piece before sending any of it, and a piece that does
  not open ends the response short instead of sending unverified bytes.

### Who may do what

- **FILE-16** A file belongs to its uploader. Every route under `/api/files`
  answers 404 `no such file` for a file that is someone else's, deleted, or does
  not exist, so the answer never says which. The one exception is
  `POST /api/files/{file_id}/restore`, which works on the caller's own deleted
  file and answers 404 `it is not there to restore` for anything else. Admin routes sit under
  `/api/admin/files` and answer for everyone's files.
- **FILE-17** Access by route (`api.json` carries the schemas and the
  `Files` tag lists every route):

  | Action | Uploader's route | Admin's route |
  |---|---|---|
  | list | `GET /api/files`: own `ready` files, session or key | `GET /api/admin/files`: everyone's `ready` files with `user_id`, `user_name`; session or admin key |
  | details, resume | `GET /api/files/{file_id}` | none |
  | download | `GET /api/files/{file_id}/download`: session or key | `GET /api/admin/files/{file_id}/download`: **session only** |
  | rename | `POST /api/files/{file_id}/rename` | `POST /api/admin/files/{file_id}/rename`: session only |
  | delete | `POST /api/files/{file_id}/delete` | `POST /api/admin/files/{file_id}/delete`: session only |
  | restore | `POST /api/files/{file_id}/restore` | `POST /api/admin/files/{file_id}/restore`: session only |
  | storage totals | `GET /api/account/storage` | `GET /api/admin/storage` |

  Delete and restore also exist as bulk routes (`POST /api/bulk/files/delete`,
  `POST /api/bulk/files/restore`; `05-http.md`). Over MCP the tools are
  `files_list`, `files_get`, `files_start_upload`, `files_finish_upload`,
  `files_download_url`, `files_rename`, `files_delete`, `files_restore`,
  `my_storage`, `admin_list_files` and `admin_storage`. The piece route has no
  MCP tool (FILE-30).
- **FILE-18** An admin API key MAY list but MUST NOT open, rename, delete or
  restore someone else's file: a leaked key must not carry off every account's
  files. When an admin opens a file that is not theirs, an activity entry
  `file opened by admin` (kind `admin`, detail `file_id`, `user_id`) MUST be
  written.
- **FILE-19** Lists take `q` (substring of the name; on the admin list also of
  the owner's display name; any case), `sort`, `dir` and the paging fields of
  `05-http.md`. Sort keys: `name`, `size`, `created_at`, and `user_name` on the
  admin list. Only `ready`, not-deleted files are listed: an upload still
  arriving is reachable only by its id (FILE-8). A deleted file is in no list;
  the page undoes a delete by id (FILE-21).
- **FILE-20** Rename: the new name is cleaned as in FILE-2 and MUST be 1-255
  bytes, else 400 `a file name must be 1-255 bytes`. Only a `ready`, not-deleted
  file can be renamed (else 404). `expect`, when given, is the name the caller
  thinks it has; a different stored name answers 409 with the current name as
  `name`, so an undo never overwrites a later rename. Only the record changes.
  Reply: `{"ok": true, "name": <as stored>}`; entry `file renamed`.
- **FILE-21** Delete is a soft delete (`02-data-model.md`): the record is
  marked with `deleted_at` and `deleted_by`, the file leaves every list and
  counts against no quota, and the bytes stay until the sweep (FILE-24). It can
  be restored for `RestoreWindow`, 10 minutes. Deleting a file already deleted
  is a 404. A file still `uploading` can be deleted. Entry `file deleted`
  (detail `file_id`, `user_id`) and webhook `file.deleted`. Restore:
  - the route for one's own files answers 404 `it is not there to restore` when
    the file is someone else's or does not exist; the admin route reaches any;
  - then, in one transaction: not deleted is 404; neither the account that
    deleted it nor an admin is 403; deleted by the owner and restored by anyone
    but the owner is 403; past the window is 409; a restore that would exceed
    the quota is 409 `file_quota`;
  - on success the file is back exactly as it was (reply: schema `File`) and the
    entry `file restored` is written.

### Storage and quota

- **FILE-22** The quota counts the sizes of the account's not-deleted files,
  **including uploads still arriving at their full declared size**, so several
  starts cannot pass the check together. The check (`used + size >
  quota` refuses; equal passes) runs in the same transaction that adds the
  record, and again on restore.
- **FILE-23** `GET /api/account/storage` answers `used_bytes` and `quota_bytes`
  for the caller. `GET /api/admin/storage` answers `used_bytes` for every
  account together plus `disk_free_bytes` and `disk_total_bytes` of the
  filesystem holding `storage/files`, left out where the system will not say.
  Free space is what an unprivileged process may use.

### Cleanup

- **FILE-24** The background job `files` (hourly, `08-background.md`) MUST remove,
  records first and bytes after, so a crash leaves a stray and never a record
  pointing at nothing:
  1. a deleted file past its undo window;
  2. an upload still `uploading` whose `updated_at` (the last piece's arrival,
     or the start) is older than `files.abandoned_upload_hours` (24);
  3. a file whose account no longer exists (so deleting an account needs no
     file code).

  Then it removes **strays**: regular files in `uploads/` and `storage/files/`
  that have no record and a modification time more than 24 hours old. Every step
  runs whatever happened to the one before it. The job's note is
  `removed <n> files, <m> strays`. It runs with `files.enabled` off too.
- **FILE-25** Switching `files.enabled` off makes every route of the feature
  answer 404 and hides the Files screen; files and records stay (`01-overview.md`
  OVR-10).

### Rate budget

- **FILE-26** `POST /api/files/{file_id}/chunks/{index}` (matched on the path
  lowercased and without a trailing slash, exactly six `/`-separated segments)
  counts against its own budget, `server.rate_limit_upload_max` (1200) per
  window (`server.rate_limit_window_seconds`) per address, not the general one
  (`server.rate_limit_max`); an upload would otherwise crawl and use up what the
  page needs. At 768 KiB a piece, the default allows about 900 MB a minute. All
  other file routes use the general budget.

### Downloads

- **FILE-27** A download MUST be an attachment of an opaque type and nothing
  more. Every response from `.../download` carries:

  | Header | Value |
  |---|---|
  | `Content-Type` | `application/octet-stream`, always |
  | `Content-Disposition` | `attachment; filename="<fallback>"; filename*=UTF-8''<encoded>` |
  | `Cache-Control` | `private, no-store` |
  | `Content-Length` | the plaintext `size` |
  | `X-Content-Type-Options` | `nosniff` (from the global headers) |

  There is no content-type sniffing and no inline preview: the type an uploader
  declares is shown in lists and never reaches a header, so an uploaded page
  cannot run as this site. The only upload-derived header value is the cleaned
  name. `<fallback>` is the name with every character outside `A-Z a-z 0-9 . -
  _` replaced by one `_` (per character); `<encoded>` is the name's UTF-8 bytes,
  each byte outside `A-Z a-z 0-9 . - _ ~` written as `%XX` with uppercase hex
  (RFC 6266). `HEAD` answers the headers only.
- **FILE-28** A file whose record exists but whose bytes are missing or not
  `size + chunks * 40` long answers 404 `no such file` and writes a log line to
  stdout (`[files] file <id> has a record but not the right data on disk`).
  A file that is not `ready` also answers 404.
- **FILE-29** Memory MUST stay flat whatever the size: pieces are read and
  opened one at a time and never held together.

### Copies

- **FILE-31** Copying an account's data (AUTH-55 to AUTH-61) makes each of the
  source's `ready`, not deleted files a new record of the target's: a new id, a
  new file key, `created_at` kept, and the bytes read and sealed again piece by
  piece under the new key and the new id (FILE-12, FILE-13), written to the uploads
  folder and moved into place. Nothing on disk is shared, so deleting either
  never touches the other. A copy that is not kept (a later part failed, or a
  dry run) leaves no bytes; a crash in the middle leaves only strays for the
  sweep.
- **FILE-32** A mirror (AUTH-69..76) copies a new file as FILE-31 does. After
  that only the name and the deleted mark travel between the two, since a
  finished file's bytes never change. A file whose bytes are missing is
  skipped and tried again next sync. A mirror deleting a copy removes its
  record in the sync's transaction and its bytes once that is kept.

- **FILE-33** Moving an account (AUTH-79 to AUTH-88): export opens each of the
  account's `ready`, not deleted files piece by piece and writes the plaintext
  into the bundle as `files/<file id>`, failing the export rather than sending a
  piece that does not open (FILE-15). Import seals each one as it arrives under
  a new id and a new file key into `uploads/<new id>`, its record keeping
  `name`, `type`, `size` and `created_at`; after the commit it moves to
  `storage/files/`. A bundle file whose size is not its record's `size` is
  `bad_bundle` (AUTH-82). An import that is not kept leaves no bytes; a crash leaves only
  strays for the sweep.

### Sending a file from a script

- **FILE-30** An API key at any role can upload and download its own account's
  files, using `Authorization: Bearer <id>.<secret>` and no CSRF token. A
  script does: start (`POST /api/files` with `{"name", "size"}`), read `id`,
  `chunk_bytes` and `chunks` from the reply, send each piece in order, then
  finish. The MCP tool `files_start_upload` answers the start reply plus
  `chunk_url` (with a literal `{index}`), `finish_tool`
  (`files_finish_upload`) and a `curl` recipe that cuts a file with `dd` and
  posts each piece; `files_download_url` answers the file's `id`, `name`,
  `size` and `url` (a `ready` file only, else the refusal `that file has not
  finished uploading`). The bytes themselves never travel through MCP.

## Wire formats

- Schemas in `api.json`: `File` (`id`, `name`, `type`, `size`, `state`,
  `chunks`, `received`, `created_at`; never the key), the start and resume
  replies (`File` plus `chunk_bytes`), the admin list rows (`File` plus
  `user_id`, `user_name`), the piece reply `{"received"}`, the rename reply,
  and the storage replies.
- Error codes named in the rules: 400 `a file needs a name and a size`, 400
  `a file name must be 1-255 bytes`, 400 `bad piece number`, 400
  `that piece is the wrong size`, 404 `no such file`, 404 `upload_lost`,
  404 `it is not there to restore`, 409 `file_too_large`, 409 `file_quota`,
  409 `that is not the next piece` (+ `received`), 409
  `some of the file has not arrived` (+ `received`), 409
  `another request is writing this upload`. Each carries the general `code` of
  `05-http.md`.
- On disk, per piece: `nonce(24) | ciphertext | tag(16)`; additional data
  `<file_id>|<index>|<chunks>`.
- Config keys: `files.enabled` (true), `files.max_file_bytes` (104 857 600),
  `files.quota_bytes_per_user` (1 073 741 824), `files.abandoned_upload_hours`
  (24), `server.rate_limit_upload_max` (1200), `server.body_limit_bytes`
  (1 MiB). All are `[live]` except the body limit (`[restart]`).

## State and flows

Record `files` (`02-data-model.md`): `id`, `user_id`, `name`, `type`, `size`,
`chunks`, `received`, `state` (`uploading` | `ready`), `key` (sealed),
`created_at`, `updated_at`, and the soft-delete pair `deleted_at`, `deleted_by`.

```
POST /api/files      quota + size checked, record(uploading, received 0)
  POST .../chunks/0  seal, write at offset 0 (creates uploads/<id>), sync, received=1
  POST .../chunks/1  seal, write at offset 1*(C+40), truncate, sync, received=2
  ...
  POST .../finish    received == chunks, size matches -> rename to storage/files/<id>,
                     state=ready
delete  -> deleted_at set (10 min undo)  -> restore: cleared, quota rechecked
        -> sweep (job `files`): record removed, then bytes
```

Order inside a piece write: validate, seal, write and truncate and sync the
data, then update the record. A crash before the record update leaves the data
one piece ahead, which the retry overwrites.

## Implementation notes

| | Go | Python |
|---|---|---|
| Storage and crypto | `server/models/file.go`; `server/encryption/encryption.go` (`ChaChaEncryptBound`) | `app/models/files.py`; `app/core/encryption.py` (`xchacha_encrypt_bound`) |
| Routes | `server/routes/files.go`; MCP recipe `server/routes/mcp_tools.go` | `app/routes/files.py`; MCP recipe `app/routes/mcp_tools.py` |
| Cleanup job | `server/jobs/files.go` (`sweepFiles`), `models.SweepFiles` in `server/models/file.go` | `app/core/housekeeping.py` (`sweep_files`), `sweep_files` in `app/models/files.py` |
| Disk space | `server/disk/space_unix.go` (`Statfs`), `space_windows.go` | `shutil.disk_usage` |
| Upload budget | `server/middleware/middleware.go` (`uploadChunk`) | `app/core/middleware.py` (`upload_chunk`) |
| Upload lock | `models.UploadLocks` | `models.UploadLocks` (`app/models/files.py`) |
| Download streaming | `SetBodyStream` with the fixed plaintext size; the connection's write deadline is moved 60 s ahead before each piece (`fileWriteWait`, `server/routes/files.go`) | Starlette `StreamingResponse` over the reader; no per-piece deadline |

## Why

- **Why pieces (FILE-1, FILE-5).** A piece is 768 KiB, under the 1 MiB
  `server.body_limit_bytes`, so no route needs a bigger limit than any other.
  That is the reason for the shape. One big request would mean raising the limit
  for every route, public sign-in included, or streaming bodies, which takes the
  limit away from every route. A multipart body also spills to the temp
  directory, which may be small and would hold the file in the clear. Both
  templates speak this same protocol. A client resumes by doing what the server
  says (FILE-8): the server keeps the count and a client never trusts its own.
- **A piece's body is the file (FILE-6, FILE-26).** Its CSRF token therefore
  comes in a header, and API keys are exempt, as everywhere. Pieces have their
  own rate budget because on the general budget an upload would both crawl and
  use up what the page needs.
- **Why a key per file (FILE-12).** Each file has a random key, and only that key
  is sealed with the secret key, in the record. So a rotation or a restore onto a
  new key rewrites one field and no file data; neither `rotate-key` nor restore
  has any code for files. Sealing files with the secret key directly would have
  meant rewriting all of `storage/` on every rotation, at twice the disk.
- **Files are always sealed (FILE-12).** With `encrypt_at_rest` on or off, as TOTP
  secrets are. The name and type are in the record, so they follow
  `encrypt_at_rest`.
- **Why the piece-bound additional data (FILE-13, FILE-15).** Every piece but the
  last is the same size, so offsets are arithmetic and the file on disk is
  nothing but sealed pieces. A piece moved, swapped with another file's or cut
  off the end fails to open, and a download decrypts one piece at a time, so
  memory stays flat and a piece that fails to open ends the connection short
  rather than sending anything unverified.
- **Why an admin key lists but does not open (FILE-18).** A leaked key must not be
  a way to carry off every account's files. An admin opening someone else's file
  is written to the activity log.
- **Why a download is an attachment (FILE-27).** The type an uploader declares is
  shown and never served, so an uploaded page cannot run as this site. Do not add
  an inline preview without serving it from another origin.
- **Why the quota check is in the creating transaction (FILE-22).** It counts
  uploads still arriving, so parallel uploads cannot pass it. A deleted file
  stops counting; restoring one checks again.
- **Why the sweep removes records first (FILE-24).** A crash then leaves a stray
  for the next run rather than a record pointing at nothing. That is also why
  deleting an account needs no code for files.
- **No MCP tool for the piece route (FILE-17, FILE-30).** MCP messages are JSON,
  so the bytes go over HTTP to the `chunk_url` the start tool returns.
- **A script that uploads a file (FILE-30).** `base`, `key` and `file` are the
  server's address, an API key and the file:

  ```bash
  base=https://app.example.com key=<id>.<secret> file=report.pdf
  size=$(wc -c < "$file")
  started=$(curl -sf -H "Authorization: Bearer $key" -H 'Content-Type: application/json' \
    -d "{\"name\":\"$file\",\"size\":$size}" "$base/api/files")
  id=$(jq -r .id <<<"$started"); chunk=$(jq -r .chunk_bytes <<<"$started"); chunks=$(jq -r .chunks <<<"$started")
  for ((index = 0; index < chunks; index++)); do
    dd if="$file" bs="$chunk" skip="$index" count=1 2>/dev/null |
      curl -sf -o /dev/null -H "Authorization: Bearer $key" -H 'Content-Type: application/octet-stream' \
        --data-binary @- "$base/api/files/$id/chunks/$index"
  done
  curl -sf -H "Authorization: Bearer $key" -H 'Content-Type: application/json' -d '{}' "$base/api/files/$id/finish"
  ```

- Soft delete and its 10-minute window: `02-data-model.md` (DATA-14 and following).
- **Why uploads sit outside `storage/`.** A half-sent file is not worth a backup
  and is still changing while one runs; finished files never change, which
  suits a backup copying them while the server runs.
