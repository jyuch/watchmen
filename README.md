watchmen
===

> But who will watch the watchmen?

`watchmen` is a supervisor for one-shot scheduled jobs. It is not a daemon: it
launches a single child process, waits for it to finish, and then exits with a
meaningful exit code. Around that single run it adds the things a bare task
scheduler entry does not give you:

- **Output capture** — the child's stdout and stderr are written to timestamped
  log files.
- **Deadline enforcement** — the child can be killed after a relative duration
  or at a wall-clock time.
- **Exit code remapping** — the child's exit code can be rewritten by a small
  embedded Lua script, so a tool with unconventional exit codes can still be
  judged correctly.
- **Failure notification** — an e-mail is sent when the run is considered
  failed.

It is written with Windows Task Scheduler in mind, but only one feature
(`--detach-console`) is Windows-specific; everything else is cross-platform.

## How it works

1. Read and parse the configuration file given by `--config`.
2. Spawn `execute.executable` with the configured arguments, working directory
   and environment variables.
3. If `[log]` is configured, copy the child's stdout and stderr into log files
   under `log.base_dir`. If `[log]` is absent, the child's output is discarded.
4. If `execute.until` is configured, kill the child once the deadline is
   reached.
5. Wait for the child to exit and take its exit code.
6. If `execute.handler` is configured, pass the exit code through the Lua
   function `handle` and use the returned value instead.
7. If the resulting code is non-zero and `[mail]` is configured, send a failure
   notification.
8. Exit. The resulting code is propagated only when
   `watchmen.passthrough_exit_code` is `true`; otherwise `watchmen` exits `0`.

## Build

```
cargo build --release
```

Lua 5.4 is vendored and compiled into the binary, so no system Lua installation
is required.

On the `*-pc-windows-msvc` targets, `.cargo/config.toml` links the MSVC runtime
statically (`-C target-feature=+crt-static`), so the resulting `watchmen.exe`
runs without the Visual C++ redistributable. `build.rs` also embeds
`media/icon.ico` into the executable on Windows.

## Usage

```
watchmen --config <CONFIG> [--log <LOG>] [--exit-code-on-error <N>] [--detach-console]
```

| Option | Type | Required | Default | Description |
| --- | --- | --- | --- | --- |
| `--config <CONFIG>` | path | yes | — | Configuration file. |
| `--log <LOG>` | path | no | — | Log output base directory for *watchmen's own* log. |
| `--exit-code-on-error <N>` | integer | no | `-1` | Exit code used when watchmen itself fails (bad configuration, spawn failure, e-mail failure, …). |
| `--detach-console` | flag | no | `false` | Detach the console. **Windows only** — the option does not exist on other platforms. |

There are no subcommands and no short options.

`--log` and `[log] base_dir` are two different things:

- `--log <DIR>` is where **watchmen** writes its own diagnostics, as a
  daily-rotated `watchmen.log` (`watchmen.log.YYYY-MM-DD`). Diagnostics are
  always written to stdout as well, whether or not this option is given.
- `[log] base_dir` in the configuration file is where the **child process's**
  stdout and stderr are captured.

`--detach-console` calls `FreeConsole()` before anything else runs. Use it when
launching watchmen from a scheduler so that no console window flashes on the
desktop.

## Configuration

The configuration file is TOML and must be UTF-8 **without a BOM**. Unknown keys
are ignored; missing required keys are an error.

### `[watchmen]` (required)

| Key | Type | Required | Default | Description |
| --- | --- | --- | --- | --- |
| `id` | string | yes | — | Identifier for this job. Used in the subject and body of the failure e-mail. |
| `passthrough_exit_code` | bool | no | `false` | When `true`, watchmen exits with the job's exit code. When `false`, watchmen always exits `0` on a completed run, even if the job failed. |

### `[execute]` (required)

| Key | Type | Required | Default | Description |
| --- | --- | --- | --- | --- |
| `executable` | path | yes | — | Program to run. |
| `current_dir` | string | no | watchmen's own working directory | Working directory for the child process. |
| `param` | array of string | no | no arguments | Arguments passed to the child process. |
| `env` | array of tables | no | inherited environment only | Extra environment variables, as a list of `{key, value}` tables. |
| `until` | table | no | no deadline | Deadline after which the child is killed. See below. |
| `handler` | path | no | no remapping | Lua script used to remap the exit code. See below. |

`env` is a *list of tables*, not a map:

```toml
[execute]
executable = "C:\\temp\\someapp.exe"
env = [
  { key = "HOGE", value = "FUGA" },
  { key = "FOO", value = "BAR" },
]
```

### `[execute.until]`

Two forms are accepted. Which one is used is determined by the keys present.

**Relative duration** — kill the child this many seconds after it was started:

```toml
[execute.until]
secs = 3600
```

**Wall-clock time** — kill the child at a given time of day:

```toml
[execute.until]
time = 20:00:00
allow_across_date = true
```

| Key | Type | Required | Default | Description |
| --- | --- | --- | --- | --- |
| `secs` | integer | yes (duration form) | — | Seconds from process start until the child is killed. |
| `time` | TOML time / datetime | yes (wall-clock form) | — | Target time of day. Only the time part is used; if seconds are omitted they default to `0`. |
| `allow_across_date` | bool | no | `false` | Behaviour when the target time has already passed today. `false`: watchmen fails immediately with `Deadline already exceeded`. `true`: use tomorrow's occurrence of that time. |

### `[log]` (optional)

The presence of this table is what enables capturing the child's output. Without
it, the child's stdout and stderr are redirected to null and lost.

| Key | Type | Required | Default | Description |
| --- | --- | --- | --- | --- |
| `base_dir` | path | yes | — | Directory the log files are written to. It must already exist. |
| `remain_only_exists` | bool | no | `false` | When `true`, a log file that ended up empty is deleted instead of being left behind as a 0-byte file. |

Log files are named after the start time and the child's process id:

```
20260808T115009+0900-12345-stdout.log
20260808T115009+0900-12345-stderr.log
```

### `[mail]` (optional)

The presence of this table is what enables failure notification.

| Key | Type | Required | Default | Description |
| --- | --- | --- | --- | --- |
| `server` | string | yes | — | SMTP server host name. |
| `port` | integer | yes | — | SMTP server port. |
| `from` | string | yes | — | Sender address. |
| `to` | array of string | yes | — | Recipient addresses. |
| `insecure` | bool | no | `false` | `false`: connect to the server over TLS. `true`: connect without encryption. |

SMTP authentication is not supported — there are no user name or password
settings. This is intended for an internal relay that accepts unauthenticated
mail from the host.

### Full example

```toml
[watchmen]
id = "someapp"
passthrough_exit_code = true

[execute]
executable = "C:\\temp\\someapp.exe"
current_dir = "C:\\temp"
param = ["-p"]
env = [
  {key = "HOGE", value = "FUGA"},
  {key = "FOO", value = "BAR"}
]
handler = "C:\\temp\\handler.lua"

[execute.until]
time = 20:00:00
allow_across_date = true

[log]
base_dir = "C:\\temp\\logs"
remain_only_exists = true

[mail]
insecure = true
server = "localhost"
port = 25
from = "watchmen+someapp@example.com"
to = ["alice@example.com", "bob@example.com"]
```

## Exit codes and notification

The run is considered failed when the final exit code — the child's code, or the
value returned by the Lua handler if one is configured — is non-zero. A failed
run triggers the e-mail if `[mail]` is present:

```
Subject: Execution failed - someapp

id: someapp
pid: 12345
date: 20260808T115009+0900
exit code: 2
```

What watchmen itself exits with:

| Situation | watchmen's exit code |
| --- | --- |
| Job completed, `passthrough_exit_code = true` | the final exit code |
| Job completed, `passthrough_exit_code = false` | `0` |
| watchmen failed (bad configuration, spawn failure, deadline already exceeded, e-mail send failure) | `--exit-code-on-error` (default `-1`) |

The default error exit code `-1` is reported as such by `cmd` and PowerShell, but
tools that display exit codes as unsigned values — Task Scheduler's *Last Run
Result* among them — show it as `0xFFFFFFFF`. Pass `--exit-code-on-error` if you
prefer a small positive value.

## Lua handler

`execute.handler` points at a Lua script used to rewrite the exit code. The file
is executed once as a chunk, and it must define a global function named `handle`
that takes the child's exit code and returns the code to use instead:

```lua
function handle(code)
    if code == 2 then return 0 end
    return code
end
```

The Lua environment is deliberately minimal. No standard library is loaded — so
`print`, `os`, `io`, `string`, `math`, `table` and `require` are all
unavailable — and watchmen exposes no globals of its own. A handler is a pure
integer-to-integer mapping and nothing more.

Handler failures are not fatal. If the file cannot be read, the chunk fails to
run, `handle` is missing, or it does not return an integer, watchmen logs a
warning and uses the child's original exit code.

## Windows Task Scheduler

The intended deployment shape is a single scheduled task whose action is:

```
Program:   C:\tools\watchmen\watchmen.exe
Arguments: --config C:\tools\watchmen\someapp.toml --log C:\tools\watchmen\logs --detach-console
```

Set `passthrough_exit_code = true` if you want the task's *Last Run Result* in
Task Scheduler to reflect whether the job succeeded.

## Resources
<a href="https://www.flaticon.com/free-icons/psychologist" title="psychologist icons">Psychologist icons created by Freepik - Flaticon</a>
