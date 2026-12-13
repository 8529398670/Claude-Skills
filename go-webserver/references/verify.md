# Verifying a new project by hand

Read this at Step 4 of SKILL.md, after `scripts/run.sh` and `scripts/login.sh`
are up. The test suite holds the same rules (`../../webserver-spec/spec/13-conformance.md`
maps each rule to its test); this walkthrough proves the running app, end to
end, before it is handed over. Rule IDs name the spec rule each check is about.

On a fresh database the server prints a one-time login link. Confirm, by
actually doing it:

- opening the printed `/login/<credential>` shows a sign-in page, and
  pressing the button logs you in and sets a cookie,
- `/api/me` reports the admin account,
- the admin panel creates a user and produces a working link for them,
- using the first link a second time fails (single-use), and so does a link
  replaced by "New link",
- a link made with **Works: 3 times** signs in three times and refuses the
  fourth; the user's row shows "Link: 2 of 3 used" in between, and
  **Cancel link** stops one made with **Any number of times / Never**,
- a POST without a `csrf_token` is rejected with 403 -- logout included.

Then exercise the API keys, because the interesting property is the ceiling
and it is the kind of thing that silently stops holding:

```bash
# in the UI: create one "user" key and one "admin" key, then
curl -H "Authorization: Bearer <admin key>" localhost:<port>/api/admin/users   # 200
curl -H "Authorization: Bearer <user key>"  localhost:<port>/api/admin/users   # 403
curl -H "Authorization: Bearer <user key>"  localhost:<port>/api/me            # role: user
```

The third line is the one worth reading: an admin who mints a user-scoped key
gets `"role":"user"` back, because the effective role is the lower of the two.
Also confirm a non-admin is refused when asking for an admin key, that a key
cannot mint a key (403, session required), that an admin key gets 201 from
`POST /api/admin/users` with a working `login_path`, that the admin's
keys get 403 from `POST /api/account/login-link` until "Sign-in links" is
switched on for them (then a link that works once), and that revoking a key kills it on the next request
and voids the unused link it made. `manage list-keys` works from a shell either way.

Then `/mcp` with the same two keys (`go test ./server/routes -run MCP` covers
all of this too, but see it once against the real server):

```bash
MCP='Content-Type: application/json'
curl -s localhost:<port>/mcp -H "$MCP" -H "Authorization: Bearer <user key>" \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/list"}'                  # no admin_* tools
curl -s localhost:<port>/mcp -H "$MCP" -H "Authorization: Bearer <admin key>" \
  -d '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"admin_list_users","arguments":{}}}'
curl -s -o /dev/null -w '%{http_code}\n' -X POST localhost:<port>/mcp -d '{}'   # 401
```

A signed-in browser posting to `/mcp` gets 403, `GET /mcp` gets 405, and
`admin_set_user_disabled` on your own account or the owner comes back with
`isError: true`. To use it from Claude Code:
`claude mcp add --scope user --transport http <name> http://localhost:<port>/mcp --header "Authorization: Bearer <key>"`.

Then the delete rules, because they are permission checks that only show up
when someone is refused. Create a second admin B and a user C, sign B in, and
confirm: B can delete C (`POST /api/admin/users/<id>/delete`), B gets 403
deleting another admin or the owner, the owner can delete an admin, nobody can
delete themselves (400), an admin key may delete under the same rules, and B
gets 403 disabling or revoking the owner. A key's owner can
delete it (`POST /api/keys/<id>/delete`) and it gets 401 on the next request;
deleting an account kills its keys too. `manage list-users` marks the owner.

Then the invite links, because they are the one public way to create an
account. In the admin panel make a link with 2 places and open it in a
private window:

- the page asks for a name and nothing is created until you press "Join as
  ..."; you land signed in as a `user`,
- a second private window typing a close spelling ("alise" for "Alice") is
  offered Alice and can sign in as her -- set a PIN as Alice and that same
  step now asks for it, and 5 wrong PINs give 429 `pin_locked`,
- a third new name gets 409 `invite_link_full`, but a returning name still
  signs in,
- an admin is never offered, and a wrong secret, an expired link, or a
  switched-off one all answer 404 `invite_link_invalid`,
- an admin API key gets 201 from `POST /api/admin/invite-links`, and the link
  stops working once that key is revoked, while `POST /api/account/pin` still
  gets 403 (a PIN is a credential of your own), and
- `manage create-invite -user-id 1 -label "Test"` prints a working
  `/join/...` path, with the server up or down.

Then passwords and 2FA, because the point of them is what they refuse. Turn on
`auth.passwords` in **Settings**, and on a user's account set a password:

- the signed-out page now has a password form, and the network panel shows only
  `password_digest` in the request, never the password,
- a wrong password, an unknown name and a blocked account all answer 400
  `invalid_login`; five tries at one name give 429 `login_locked`,
- turn on **Two-factor** and sign in again by password, by a new login link,
  and by an invite link: each asks for the code before it signs anyone in,
- a used code or recovery code is refused the second time,
- an invite-link claim on an account with a password and no PIN answers 403
  `use_password`, and
- `auth.passwords: false` makes `/api/login/password` answer 404, and turning
  it back on restores the password.

Then instances, because their point is what one cannot see of another. Turn on
two-factor for the owner first (`instances.owner_two_factor_required` refuses a
second instance until it is on, 403 `two_factor_needed`). On the Instances
screen create a second instance (its first admin's link is shown once), then:

- `manage list-instances` shows both, and `/api/me` for each says its own
  `scope`, with `instance.name` only for the owner's seat,
- Open signs the owner in as the seat of that instance (a hand-off: the
  control session ends), the seat has no password, PIN or two-factor
  (409 `owner_seat`), and **Back to Instances** returns,
- an account made in one instance is not in the other's Users list, the same
  username can exist in both, and a key or link from one answers 401 in the
  other (it names its scope),
- an `instance_admin` (appointed from the screen) acts on `admin` and below,
  gets 404 from `/api/owner/settings` and the Instances routes, and reads only
  its own instance's Logs,
- a limit set to 1 account answers 409 `instance_full` on the next account,
- Archive makes that instance's credentials fail like any bad one, and
  Restore brings it back unchanged,
- Download gives a `.tar.gz`, and `manage restore-instance -from <file> -yes`
  puts it back while the other instance keeps serving, and
- a control key (Connect in control) lists, creates and renames instances and
  appoints their instance admins, gets 404 from everything else, and create
  answers `portal_key`, whose account may reissue the new instance admin's
  login link.

Then the features an admin and the owner lean on:

- with `server.maintenance: full`, a browser that is not the owner gets the
  maintenance page and the owner's session still works,
- an admin can make a key for a user on All keys, and that user sees who made it,
- with two sessions signed in, ending one from the other and then clicking
  anything in the ended one lands on the signed-out page saying why, not on a
  banner reading "not authenticated",
- the Appearance screen switches the theme (without `appearance`, the navbar's
  button switches Default between light and dark, signed in and signed out, and with it there is
  no navbar button); a fresh browser opens light whatever the system is set to,
  and a choice survives a reload and follows the account to another browser;
  new, duplicate, rename and delete work and undo; a fine-tune color set
  unreadable is flagged and Reset brings back the readable one; an admin's
  change on "Defaults for everyone" reaches a user who has not changed their
  own list, and not one who has,
- double-clicking **Create login link** makes one account,
- **QR code** beside a login or invite link shows a code that scans to that link,
  and a new link hides the old code,
- dropping files on the Files screen uploads them, Cancel leaves nothing behind,
  and the bar under the upload field shows what is used of the quota,
- with `server.announcement` set, the banner shows within five minutes of coming
  back to an open tab; dismissing it sticks, and a changed message comes back,
- **Sessions** on a user's row lists their devices and can end one; another admin
  sees no addresses, and only the owner reaches the owner's,
- a failed webhook delivery has a **Resend** button that adds a new row and leaves
  the failed one listed,
- `/api/api.json` is 401 signed out and 200 signed in.

Then the logs, because the point of them is that nobody but the owner sees
them and nothing secret is in them:

- signed in as the owner, **Logs** is in the sidebar; today is open and
  shows your sign-in (`Sign-in`), the requests behind it, and `Page` entries
  for the screens you opened and buttons you clicked,
- `status:4xx`, `kind:auth,admin`, `user:<name>` and free words narrow the
  list; a day folds and unfolds; clicking a row shows its JSON,
- signed in as a second admin there is no Logs entry, and
  `curl -b <their cookie> /api/owner/logs/days` is 404 -- as is any API key,
  the owner's admin key included,
- with `server.encrypt_at_rest: false`, `grep` the login link's secret in
  `<app dir>/logs/*.jsonl`: it is not there (the path is `/login/…`),
- `manage logs` lists the days and `manage logs -day <today> -q kind:auth`
  prints entries, with the server up or down, and
- "Prune now" with `logs.retention_days: 1` removes an older day file
  (copy today's to an older date to have one) and never today.

Then the Settings screen, because it writes a file the server runs on:

- signed in as the owner, **Settings** is in the sidebar; another admin and
  any API key get 404 from `/api/owner/settings`, and the response never
  contains the key in `config/secret.key`,
- changing `server.rate_limit_max` and saving applies at once (a `[req]`
  line count, or a 429 sooner), and `git diff --no-index config/defaults.yaml
  config/config.yaml` shows only that value changed -- every comment kept,
- changing `server.port` shows "Saved. The server keeps running with ..."
  until `scripts/run.sh` restarts it on the new port,
- editing `config.yaml` by hand (or `scripts/run.sh config set
  logs.echo false`) is picked up within a few seconds (`[config] config.yaml
  reloaded: live logs.echo`), and a hand edit made while the form is open
  makes its Save answer "changed while you were editing" instead of
  overwriting it,
- `server.port: 0` written by hand is reported on the Settings screen and the
  log, and the server keeps running; Ctrl+Z after a save puts the old values
  back, and
- a `config.yaml` with `server.secret_key` in it (an older project) has the
  key moved into `secret.key` by the next `scripts/run.sh`, which says so, and
  the existing accounts still sign in.

`server.secure_cookies: false` matters locally: a `Secure` cookie is
silently dropped over plain http, so login appears to succeed and then does
nothing. That symptom is almost always this setting. Set it back to `true`
for anything served over https.

`manage` works whether or not the server is running: with the server up it
sends the command over the control socket, and with it stopped it opens the
database directly. It prints which route it took on stderr. If a command
fails with a lock timeout, the server was started with
`server.control_socket: false`, or the command ran in a separate `docker run`,
which cannot see the running container's socket (use `docker exec`).
`manage restore` and `manage rotate-key` are the
exceptions: they need the server stopped.

To check backups, run `manage backup` with the server up (format 2: `control.db`
and every instance), stop it, and run `manage restore -from <file> -yes`. Tell the user a backup leaves `secret.key`
out unless they pass `-include-key`, and that it cannot be read without that key.

If the user wants the single-file build, verify that too rather than assuming
it works: `scripts/build.sh` for their platform, then run the binary from an empty
directory and confirm the startup log says `[assets] static=embedded` and the
page still renders. That is the one check that proves the embed worked.

