# Verifying a new project by hand

Read this at Step 4 of `SKILL.md`, after `scripts/run.sh` and
`scripts/login.sh` are up. The tests (`../../webserver-spec/spec/13-conformance.md`
maps each rule to its test) hold the same rules; this walkthrough proves the
running app, end to end, before it is handed over. Rule IDs name the spec rule
each check is about. A project scaffolded without a feature skips that
feature's checks.

## Start

```bash
scripts/run.sh            # in one terminal
scripts/login.sh          # in another: prints a login link
```

`scripts/run.sh` ends with `Ready: <url>`. On a plain `http://` address with
`server.secure_cookies: true` it says what to change. On a fresh database the
server also prints the owner's link, headed `LOGIN LINK -- first-run`.

`GET /api/health` answers 200, and so does `GET /api/ready`.
`scripts/run.sh health` prints nothing and exits 0; a failure says `unhealthy:`
and exits 1 (CLI-5).

## Sign-in

Confirm, by doing it:

- opening the printed `/login/<credential>` shows a sign-in page, and pressing
  the button logs you in and sets the `<slug>_session` cookie;
- `GET /api/me` reports the owner, with `"contract": 4`;
- the admin panel creates a user and produces a working link for them;
- using a link a second time fails (single-use), and so does a link replaced
  by "New link";
- a link made with **Works: 3 times** signs in three times and refuses the
  fourth, and **Cancel link** stops one that works any number of times;
- a POST without the CSRF token is rejected with 403, logout included.

## API keys and the ceiling

In the UI create one `user` key and one `admin` key, then:

```bash
curl -H "Authorization: Bearer <admin key>" localhost:<port>/api/admin/users   # 200
curl -H "Authorization: Bearer <user key>"  localhost:<port>/api/admin/users   # 403
curl -H "Authorization: Bearer <user key>"  localhost:<port>/api/me            # role: user
```

An admin who mints a user key gets `"role":"user"` back: the effective role
is the lower of the two. Also confirm that a non-admin cannot ask for an admin
key, that revoking a key kills it on the next request, and that
`scripts/run.sh manage list-keys` works with the server running or not.

## MCP

```bash
MCP='Content-Type: application/json'
curl -s localhost:<port>/mcp -H "$MCP" -H "Authorization: Bearer <user key>" \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/list"}'                  # no admin_* tools
curl -s localhost:<port>/mcp -H "$MCP" -H "Authorization: Bearer <admin key>" \
  -d '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"admin_list_users","arguments":{}}}'
curl -s -o /dev/null -w '%{http_code}\n' -X POST localhost:<port>/mcp -d '{}'   # 401
```

A signed-in browser posting to `/mcp` is refused, and
`admin_set_user_disabled` on your own account or the owner's comes back with
`isError: true`. To use it from Claude Code: `claude mcp add --scope user
--transport http <name> http://localhost:<port>/mcp --header "Authorization:
Bearer <key>"`.

## Who may delete whom

Create a second admin B and a user C, sign B in, and confirm: B can delete C
(`POST /api/admin/users/<id>/delete`), B gets 403 deleting another admin or the
owner, the owner can delete an admin, nobody can delete themselves, and B gets
403 disabling or revoking the owner. A key's owner can delete it
(`POST /api/keys/<id>/delete`), and it answers 401 on the next request.
`manage list-users` marks the owner.

## Invite links

The one public way to create an account. In the admin panel make a link with
2 places and open it in a private window:

- the page asks for a name, and nothing is created until you press "Join as
  ...";
- a second window typing a close spelling is offered the existing name;
- set a PIN on that account and the same step asks for it, and five wrong PINs
  answer 429 `pin_locked`;
- a third new name gets 409 `invite_link_full`, but a returning name still
  signs in;
- a wrong secret, an expired link and a switched-off one answer 404
  `invite_link_invalid`;
- an invite-link claim on an account with a password and no PIN answers 403
  `use_password`;
- `scripts/run.sh manage create-invite --user-id 1 --label "Test"` prints a
  working `/join/...` link.

## Passwords and two-factor

Turn on `auth.passwords` in **Settings**, and set a password on a user:

- the signed-out page has a password form, and the network panel shows only a
  digest, never the password;
- a wrong password, an unknown name and a blocked account all answer 400
  `invalid_login`, and repeated tries at one name answer 429 `login_locked`;
- with **Two-factor** on, signing in by password, by a new login link and by an
  invite link each asks for the code first, and a used code is refused the
  second time;
- `auth.passwords: false` makes `/api/login/password` answer 404.

## Logs

- signed in as the owner, **Logs** is in the sidebar and today shows your
  sign-in and the requests behind it;
- a second admin has no Logs entry, `GET /api/owner/logs/days` answers 404 to
  them, and to every API key;
- with `server.encrypt_at_rest: false`, `grep` for a login link's secret in
  `<app dir>/logs/*.jsonl` finds nothing: the path is logged as `/login/...`;
- `scripts/run.sh manage logs` lists the days, and
  `scripts/run.sh manage logs --day <today> --q kind:auth` prints entries.

## Instances

Turn on two-factor for the owner first (`instances.owner_two_factor_required`
refuses a second instance until it is on: 403 `two_factor_needed`). On the
Instances screen create a second instance, then:

- `/api/me` for each says its own `scope`;
- Open signs the owner in as the seat of that instance, the seat has no
  password, PIN or two-factor (409 `owner_seat`), and **Back to Instances**
  returns;
- an account made in one instance is not in the other's Users list, and a key or
  link from one answers 401 in the other;
- a limit of 1 account answers 409 `instance_full` on the next one;
- Archive makes that instance's credentials fail, and Restore brings it back
  unchanged;
- Download gives a `.tar.gz`, and
  `scripts/run.sh manage restore-instance --from <file> --yes` puts it back
  while the other instance keeps serving.

## What runs without anyone asking

- **Jobs** (`GET /api/owner/jobs`) shows `purge` and the others as having run
  within a minute of the first start;
- with two sessions signed in, the Account screen lists both, and ending the
  other gets it 401 on its next request;
- double-clicking **Create login link** makes one account;
- dropping files on the Files screen uploads them, and Cancel leaves nothing
  behind;
- with `server.maintenance: full`, a browser that is not the owner gets the
  maintenance page and the owner's session still works;
- `/api/api.json` is 401 signed out and 200 signed in;
- with `metrics.enabled`, `/metrics` is 401 anonymous and 200 for an admin key;
- a forced 500 shows a reference, and that reference pasted into the Logs
  search finds the line.

## Settings

- signed in as the owner, **Settings** is in the sidebar; another admin and any
  API key get 404 from `/api/owner/settings`, and the reply never contains the
  key;
- changing `server.rate_limit_max` and saving applies at once, and a diff of
  `config/defaults.yaml` and `config/config.yaml` shows only that value
  changed, with every comment kept;
- changing `server.port` is saved and applied after a restart;
- editing `config.yaml` by hand is applied within about two seconds, for a
  `[live]` key; a bad edit is reported and ignored, and the server keeps
  running.

## Backups and the key

```bash
scripts/run.sh manage backup
scripts/run.sh manage paths
```

`backup` writes `backup-<stamp>.tar.gz` under `<app dir>/backups` while the
server runs. `restore` and `rotate-key` refuse while a server runs. In a
container the same commands are `docker exec -it <container> /app/server
manage ...`; `docker/restore.sh` and `docker/rotate-key.sh` do the stopped
work for you.

## Docker

```bash
docker/run.sh
```

The first run writes `config/config.yaml` and `config/secret.key` and stops for
review; run it again. Then check:

- `docker ps` shows the container healthy, and `docker/run.sh` printed
  `Ready: <url>`;
- the container runs as uid 10001, with a read-only root filesystem
  (`docker inspect`);
- `docker exec <container> /app/server version` prints the build stamp;
- `scripts/login.sh --docker` prints a login link for the container's own
  database;
- editing the `docker:` section of `config/config.yaml` and running
  `docker/run.sh` again shows what changed and asks first.

## What the tests cover

The template's model tests and `src/contract_tests.rs` run with `cargo test`.
They do not exercise HTTP routes, so the checks above are what prove a route.
