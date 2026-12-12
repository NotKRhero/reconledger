<h1 align="center">RECON LEDGER</h1>

<p align="center">one encrypted file for your whole bug bounty program: scope, subdomains, endpoints, notes, findings, screenshots and reports.</p>
<p align="center">tags : bug bounty, subdomain scanner, recon tool, pentest, encrypted notes, report generator</p>

  <img width="789" height="114" alt="ascii-art-text (2)" src="https://github.com/user-attachments/assets/cfac0189-9643-4fd1-8a1e-bef71c8ca984" />

## What is this?

`reconledger` is a notebook for security work. You give it a target. It keeps everything you learn about that target in one encrypted file on your computer. It can also find subdomains, test for some common bugs, and write the report for you.

It does not need a server, an account or the cloud. One binary, one file, one passphrase.

## Install

**From source (needs Rust):**

```sh
cargo install --git https://github.com/NotKRhero/reconledger --locked
```

**Prebuilt binary:** open [Releases](https://github.com/NotKRhero/reconledger/releases) and download the file for your system. Unpack it and put `rl` somewhere in your `PATH`.

**Homebrew:**

```sh
brew install NotKRhero/tap/reconledger
```

Check it works:

```sh
rl --version
```

## Two programs, one vault

A release gives you two files. They read the same vault and use the same
commands.

| File | What it opens |
|---|---|
| `rl` / `rl.exe` | The console: type commands in a coloured window, nothing else needed |
| `rl-tui` / `rl-tui.exe` | The full screen terminal interface with panes and tabs |

### Windows: just click it

Double click `rl.exe`. The console opens by itself. If Windows Terminal is
installed, `rl` opens in its own Windows Terminal window. If not, it uses the
normal console window. Double click `rl-tui.exe` for the full screen interface.

The window is your terminal program, so you can make it look how you want. In
Windows Terminal: Settings → Appearance → Background opacity, colour scheme,
font. Git Bash and other terminals work the same way.

The old way still works. Give a command and `rl` stays in the window you ran it
from:

```powershell
.\rl.exe shell
.\rl.exe tui
.\rl.exe serve --port 8787
```

## The console

Run `rl` with no command (or `rl shell`) and you get one window with everything
in it. You type a short command, and no `rl` prefix. The passphrase is asked
once, at the start.

```
rl:acme > discover
rl:acme > scan
rl:acme > report
```

| Command | What it does |
|---|---|
| `targets` | List every target |
| `use <name>` | Pick the target for the next commands |
| `add <name> [scope]` | Add a target, scope is free text: `*.example.com` |
| `subs`, `endpoints`, `findings`, `notes` | Show the rows of the current target |
| `discover` | Find subdomains and check which ones answer HTTP |
| `scan` | Run the safe checks |
| `report` | Save a Markdown report into `reports/` |
| `report --print` | Show the report in the window instead |
| `tui` | Open the full screen interface, `q` brings you back |
| `web [port]` | Start the browser interface and open it |
| `settings`, `set <key> <value>` | Show and change the settings |
| `help`, `clear`, `version`, `exit` | The rest |

A target name is optional in every command that takes one. The current target in
the prompt is used.

## Your first target in 6 steps

```sh
# 1. make the encrypted vault (one file, one passphrase)
rl init

# 2. add the program you are hunting on
rl target add acme

# 3. paste the scope from the program page into a file, then load it
rl target add acme --scope-file scope.txt

# 4. find subdomains automatically (DNS lookups only)
rl discover acme --domain acme.test

# 5. test the endpoints you found
rl scan acme

# 6. read the result in the terminal UI or in the browser UI
rl tui
rl serve
```

`scope.txt` contains one entry per line:

```
acme.test
*.acme.test
api.acme.test
```

## What each command does

| Command | What it does |
|---|---|
| `rl init` | Create the encrypted vault |
| `rl target add <name> --scope-file <file>` | Add a program and its scope |
| `rl discover <target> --domain <domain>` | Find subdomains with DNS lookups and save them |
| `rl scan <target>` | Send safe test requests to in-scope endpoints and log possible bugs |
| `rl import subfinder <target> --stdin` | Read subfinder JSONL output |
| `rl import httpx <target> --stdin` | Read httpx JSONL output (hosts, status codes) |
| `rl import katana <target> --stdin` | Read katana JSONL output (endpoints) |
| `rl import nuclei <target> --stdin` | Read nuclei JSONL output (findings) |
| `rl sub list <target>` | List subdomains |
| `rl endpoint list <target>` | List endpoints |
| `rl note add <target> --title "..."` | Write a note |
| `rl finding add <target> --title "..."` | Write a finding |
| `rl screenshot <target> <url>` | Save a PNG of a page in the vault |
| `rl report <target> --format hackerone` | Make a Markdown report |
| `rl shell` | The interactive console (same as no command) |
| `rl payload --class sqli` | Print payloads to try by hand |
| `rl checklist intermediate` | Print a test plan for your level |
| `rl tui` | Terminal UI |
| `rl serve` | Browser UI on `http://127.0.0.1:8787` |

Run `rl <command> --help` for every flag.

## Automatic subdomain discovery

```sh
rl discover acme --domain acme.test
rl discover acme --domain acme.test --http
rl discover acme --domain acme.test --wordlist my-words.txt --concurrency 40
```

How it works:

1. It tries a built-in list of 100 common names (`www`, `api`, `admin`, `dev`, `staging`, ...) or your own list.
2. It asks DNS for each name. Names that answer are saved to the ledger.
3. It checks for a wildcard record first. If `*.acme.test` answers for every name, it warns you and drops hosts that look like the wildcard.

This finds names that exist in DNS. It only asks a public resolver, so it is quiet and fast. It does not attack anything.

Add `--http` to check which hosts answer a web request. Those hosts become endpoints with their status code, ready for `rl scan` and the UI. You can also do it with httpx and import the result:

```sh
subfinder -d acme.test -silent | httpx -silent -json | rl import httpx acme --stdin
```

## The scanner

```sh
rl scan acme
rl scan acme --checks sqli,xss
rl scan acme --checks redirect --max-endpoints 20
```

What it checks, on `GET` endpoints that have query parameters:

| Check | How | Reported as |
|---|---|---|
| `sqli` | Sends `'` after the normal value and looks for database error text | high |
| `xss` | Sends `<rlcanary01>` and looks for the same bytes back in an HTML page | medium |
| `redirect` | Sends `https://rl-canary.example/` to redirect-like parameters and reads `Location` | medium |
| `crlf` | Sends a value with CRLF and checks for the injected response header | medium |

Every hit is written to the ledger as a finding with the URL, the parameter, the payload and the evidence. The report command picks it up.

**What it does not do:** it does not extract data, run shell commands, brute force logins or exploit anything. It sends a handful of harmless probes. You confirm each hit by hand before you report it. Automatic "proof" of a bug is how false reports happen, and false reports cost you reputation and payout.

**Scope guard:** a request is only sent when the host matches the scope text of the target. Exact hosts and `*.wildcard` entries work. If the list is empty, the scan stops. Do not remove this guard: testing a host that is out of scope can be a crime and will get you banned from the program.

**Rate:** one request every 40 ms, with a 10 second timeout. Small and polite by default.

## Browser UI

```sh
rl serve
```

The page opens in your browser at `http://127.0.0.1:8787`. You can do the work
from there, not only look at it:

- **find subdomains** runs `discover` for the selected target
- **run the checks** runs `scan`
- **get report** downloads the Markdown report
- **+ new target** adds a target with its scope

It shows targets, subdomains, endpoints, parameters, notes and findings in tabs,
with a filter box. It listens on `127.0.0.1` only, so other machines cannot
reach it. Stop it with `ctrl-c`; the vault is sealed on exit.

```sh
rl serve --port 8787          # pick another port
rl serve --no-open            # do not open the browser
```

The same page runs inside the console with `web`.

## Terminal UI

```sh
rl tui
```

Three panes and eight tabs. The bottom line always shows the keys you can
press. The same list is behind `?`.

| Key | Action |
|---|---|
| `1`..`8` or `Tab` | Switch tab |
| `←` / `→` or `[` / `]` | Previous / next target |
| `Enter` | Open the selected target (on the Overview tab) |
| `j` / `k` | Move down / up |
| `g` / `G` | Jump to top / bottom |
| `/` | Filter rows |
| `a` | Add a row |
| `d` | Delete the selected row |
| `v` | View the selected row |
| `r` | Reload |
| `?` | Help |
| `q` | Quit and seal the vault |

To change target: press `1` for the target list, move with `j` / `k`, then press
`Enter`. Or use `←` / `→` from any tab.

## Screenshots and Chrome

`rl screenshot` uses a real Chrome or Chromium in headless mode. You must install it first. The tool looks for `google-chrome`, `google-chrome-stable`, `chromium` or `chromium-browser` in your `PATH`.

**macOS**

```sh
brew install --cask google-chrome
# or
brew install --cask chromium
```

**Ubuntu / Debian**

```sh
sudo apt update
sudo apt install -y chromium-browser
# if that package is a snap wrapper, install Chrome instead:
wget https://dl.google.com/linux/direct/google-chrome-stable_current_amd64.deb
sudo apt install -y ./google-chrome-stable_current_amd64.deb
```

**Fedora**

```sh
sudo dnf install -y chromium
```

**Windows**

```powershell
winget install Google.Chrome
# or
choco install google-chrome
```

Then check that the shell finds it:

```sh
google-chrome --version      # macOS/Linux
chromium --version
```

```powershell
& "C:\Program Files\Google\Chrome\Application\chrome.exe" --version
```

If Chrome is installed but not in `PATH`, add its folder to `PATH` and open a new terminal. Then:

```sh
rl screenshot acme https://acme.test --out shots/
```

Each PNG is stored inside the vault, not on disk.

## Importers

| Tool | Command |
|---|---|
| subfinder | `subfinder -d acme.test -json \| rl import subfinder acme --stdin` |
| httpx | `httpx -json -l hosts.txt \| rl import httpx acme --stdin` |
| katana | `katana -u https://acme.test -json \| rl import katana acme --stdin` |
| nuclei | `nuclei -u https://acme.test -json \| rl import nuclei acme --stdin` |

A broken line is counted as skipped and never stops the import.

## Payloads and checklists

```sh
rl payload --list-classes
rl payload --class sqli --level basic
rl payload --search sleep
rl checklist advanced
```

Payloads are text you copy into Burp, curl or your own scripts. They cover SQL injection, XSS, SSRF, open redirect, LFI, SSTI, XXE, command injection and CRLF, in three levels.

## Reports

```sh
rl report acme                                   # prints to the terminal
rl report acme --out report.md                   # saves one file
rl report acme --out reports/                    # saves reports/acme-generic.md
rl report acme --format hackerone --out report.md
```

In the console, `report` saves the file by default, and `report --print` shows
it. In the browser, the **get report** button downloads it.

Findings, endpoints, subdomains and notes are filled into a Markdown template. Edit the file before you submit it.

## How the encryption works

- The vault is one SQLite database, encrypted with `age` and a passphrase (scrypt key).
- Opening the vault decrypts it to a private `0700` directory with a `0600` database file.
- Closing the vault (normal exit, `q` in the TUI, `ctrl-c`, or an error) re-encrypts it, overwrites the plaintext three times and deletes it.
- The vault file itself is written atomically and is readable only by your user.

The passphrase is never stored. If you lose it, the data is gone. Use `rl rekey` to change it.

## FAQ

**Is this a SQL injection tool like sqlmap?**
No. It sends one quote to a parameter and looks for a database error. That tells you where to look. sqlmap, Burp and manual work still do the exploitation.

**Does it replace Burp or nuclei?**
No. It keeps the results of those tools in one place and adds a light first pass.

**Can I scan a target that is not in my scope?**
No. The scanner refuses any host that is not in the scope text.

**Is the data sent anywhere?**
No. The only network traffic is the DNS lookups of `discover` and the probes of `scan`. Both go straight from your machine to the target.

**`rl serve` fails with `bind 127.0.0.1:9000` on Windows**
Windows keeps some port ranges for itself (Hyper-V, WSL, Docker). Pick another port: `rl serve --port 8081`. To see the reserved ranges, run `netsh interface ipv4 show excludedportrange protocol=tcp`.

**Where are my files?**
One file: `~/.reconledger/vault.age` on Linux and macOS, and `C:\Users\<you>\.reconledger\vault.age` on Windows. Everything else (targets, subdomains, endpoints, notes, findings, screenshots) is inside it. The settings file sits in the platform config folder of your user, at `reconledger/config.toml`. Use `--vault <path>` or `RL_VAULT` to pick another vault file, and `RL_PASSPHRASE` for scripts. While a command runs, the decrypted database is a temp file in your system temp folder; it is overwritten and deleted when the command ends.

## Only test what you are allowed to test

Use this tool only on systems you own or systems where the program rules allow testing, and only inside the scope you were given. The scope guard is there to help you stay legal. It is not a permission slip.

## Roadmap

- [x] Encrypted single file vault
- [x] Targets, subdomains, endpoints, params, notes, findings
- [x] subfinder / httpx / nuclei / katana importers
- [x] Headless Chrome screenshots
- [x] Markdown reports for HackerOne and Bugcrowd
- [x] Terminal UI with eight tabs
- [x] Payload library and level checklists
- [x] Automatic subdomain discovery
- [x] Scope checked scanner for SQLi, XSS, open redirect and CRLF
- [x] Local browser UI that can start work and download reports
- [x] Interactive console with its own command set and settings
- [ ] POST and JSON body checks
- [ ] Proxy capture import (Burp XML)
- [ ] Diff two vault snapshots

MIT licensed. See [LICENSE](LICENSE).
