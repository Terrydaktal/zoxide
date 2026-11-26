<!-- markdownlint-configure-file {
  "MD013": {
    "code_blocks": false,
    "tables": false
  },
  "MD033": false,
  "MD041": false
} -->

<div align="center">

<sup>Special thanks to:</sup>

<table>
  <tr>
    <td align="center">
      <!-- markdownlint-disable-next-line MD013 -->
      <a href="https://go.warp.dev/zoxide"><img alt="Sponsored by Warp" width="230" src="https://raw.githubusercontent.com/warpdotdev/brand-assets/refs/heads/main/Github/Sponsor/Warp-Github-LG-03.png" /></a>
      <div><sup><b>Warp, built for coding with multiple AI agents.</b></sup></div>
      <div><sup>Available for macOS, Linux, and Windows.</sup></div>
      <div><sup>
        Visit
        <a href="https://go.warp.dev/zoxide"><u>warp.dev</u></a>
        to learn more.
      </sup></div>
    </td>
    <td align="center">
      <!-- markdownlint-disable-next-line MD013 -->
      <a href="https://www.recall.ai/careers?ashby_jid=7b02811e-bc91-4ef2-925d-f56a5acac13b&utm_source=github&utm_medium=sponsorship&utm_campaign=zoxide"><img alt="Sponsored by Recall.ai" width="230" src="https://github.com/user-attachments/assets/0c5cb177-561c-4637-bef6-cf584939c829" /></a>
      <div><sup>Processing over 3TB/s of video at peak load,</sup></div>
      <!-- markdownlint-disable-next-line MD013 -->
      <div><sup>now <a href="https://www.recall.ai/careers?ashby_jid=7b02811e-bc91-4ef2-925d-f56a5acac13b&utm_source=github&utm_medium=sponsorship&utm_campaign=zoxide">hiring in SF.</a></sup></div>
    </td>
  </tr>
</table>

<hr />

# zoxide

[![crates.io][crates.io-badge]][crates.io]
[![Downloads][downloads-badge]][releases]
[![Built with Nix][builtwithnix-badge]][builtwithnix]

zoxide is a **smarter cd command**, inspired by z and autojump.

It remembers which directories you use most frequently, so you can "jump" to
them in just a few keystrokes.<br />
zoxide works on all major shells.

[Getting started](#getting-started) •
[Installation](#installation) •
[Configuration](#configuration) •
[Integrations](#third-party-integrations)

</div>

## Getting started

![Tutorial][tutorial]

```sh
z foo              # cd into highest ranked directory matching foo
z foo bar          # cd into highest ranked directory matching foo and bar
z foo /            # cd into a subdirectory starting with foo

z ~/foo            # z also works like a regular cd command
z foo/             # cd into relative path
z ..               # cd one level up
z -                # cd into previous directory

zi foo             # cd with interactive selection (using fzf)

zoxide feedback foo --path ~/the/intended/directory
                   # teach zoxide that a directory is the intended result

z foo<SPACE><TAB>  # show interactive completions (bash 4.4+/fish/zsh only)
```

Read more about the matching algorithm [here][algorithm-matching].

### Query ranking and display

`zoxide query`, `z`, and `zi` use the unified `fuzzy-rank::path::fuzzy` adaptor
and the same final ordering, including the caller-owned hard classes described
below. First-result queries stop before typo matching if any exact candidate
exists, because those classes place every exact match before every typo match.
`query --list` also includes typo alternatives unless an exact whole-basename
match exists. `zi` includes all eligible exact and typo alternatives.
`_ZO_TYPO_FALLBACK=0` disables typo matching without disabling exact matching.
With no keywords, queries browse database entries by descending frecency and
then alphabetical path, without tokenization, typo work, or model inference.

The fuzzy-rank comparator uses this fifteen-stage ordering:

1. `[PATH.EXACT_BASENAME_COMPONENT]` Exact whole query-token phrase in the basename component.
2. `[PATH.EXACT_COMPONENT]` Exact whole query-token phrase in any component.
3. `[CORE.EXACT_PHRASE_PRESENT]` Exact whole-query phrase presence within one path component.
4. `[CORE.EXACT_SUBPHRASE_COUNTS_VECTOR]` Exact proper contiguous query-token subphrase-presence vector, descending and lexicographic.
5. `[CORE.EXACT_COVERAGE]` Exact distinct query-token coverage, descending.
6. `[PATH.ORDERED_COMPOUND_COVERAGE]` Ordered query coverage reconstructed across path-token boundaries.
7. `[CORE.ALIGNMENT_COST_VECTOR]` Alignment and fragmentation cost, worst alignment first.
8. `[CORE.ORDER_VIOLATION_DISTANCE]` Query-to-candidate token assignment inversion count, ascending.
9. `[PATH.SEGMENT_VECTOR]` Segment-count vector, preferring the basename and then nearer ancestors.
10. `[CORE.POSITION_VECTOR_SIMPLE]` Whole-or-prefix/suffix/middle count vector, descending and lexicographic.
11. `[CORE.SCORE_DESC]` Caller-provided frecency score, descending.
12. `[CORE.TYPO_COST_VECTOR]` Per-query-token weighted core typo costs, worst cost first.
13. `[CORE.INSERTION_VECTOR]` Per-query-token candidate-side insertion counts, worst count first.
14. `[PATH.DEPTH]` Path depth, ascending.
15. `[CORE.KEY_ASC]` Path string, ascending.

Each bracketed name identifies the fuzzy-rank code implementing that stage.
`TypoMatch.exact` is not an additional fuzzy-rank comparator stage; zoxide does
use it in its caller-owned hard classes and ambiguity policy. Repeated names in
other adaptors mean the implementation is genuinely shared.

These are strict lexicographic pipelines, not independently weighted scores.
Each stage partitions only candidates tied at every preceding stage; a later key
cannot compensate for a worse earlier key. Comparison code accesses subordinate
keys only when the preceding keys compare equal. First-result matching skips
the entire typo alignment stage when the exact partition is non-empty. Metrics
emitted together by one required typo alignment are retained rather than
recomputing that alignment once per key.

The path-specific keys mean:

- `segment` is a count vector `[basename_matches, parent_matches, ...]`, with
  trailing zeroes omitted. Two basename token matches give `[2]`; one basename
  and one parent token match give `[1, 1]`. Larger earlier counts win.
- `position` is `[whole_or_prefix_matches, suffix_matches, middle_matches]`.
  Each matched query token adds one to its position class. Larger earlier counts win.
- `insertions` retains per-query-token candidate-side text not covered by the
  selected match. The comparator sorts these counts worst-first before comparing.
- `c` is the shared weighted typo cost. Exact matches always display `c=0`.
- Exact phrase runs use token-prefix exactness and never cross a path separator.
- Exact distinct coverage can collect query tokens from different path components.

First-result queries consider every eligible candidate under the final policy
and retain the best five for selection and ambiguity diagnostics. There is no
pre-feedback top-256 cutoff. List and interactive modes sort with the same
`PathRanker`, so their leading result agrees with first-result selection unless
the latter deliberately rejects an unresolved typo tie. Each path is prepared
once per query; component/token preparation is lazy, and common single-token and
multi-token alignments (including failures) are cached within the query. First-result
and fallback searches discard pending typo work as soon as their existing exact-match
rules make it unnecessary. No candidate is removed by a heuristic or top-N admission
cutoff. Every execution strategy retains the same lazy exact evidence.

Interactive rows are formatted into a reusable buffer and written individually, so
each completed row is available to fzf immediately without buffering multiple rows.
Bare non-interactive queries select the highest-scored directory without sorting the
entire database. Storage reads are bounded by the existing format limits, and atomic
writes retain their sync and ownership handling. These execution changes do not alter
the ranking policy or add candidate filesystem probes.

### Personal preferences

zoxide records explicit interactive selections and feedback corrections in
`preferences.zo` beside `db.zo`. Ordinary non-interactive query results are not
silently recorded as preferences, because an automatic selection may be wrong.
The file is bounded and independent of the directory database. A query-to-directory
preference is considered after the hard path-match class and lexical prefix,
so repeated choices can resolve genuine ambiguities without allowing a
remembered preference to defeat stronger lexical evidence.

Use `zoxide feedback <keywords...> --path <directory>` when a query selected the
wrong directory. This records an explicit correction without requiring a second
interactive search. When the intended directory was among the matched
candidates, the same command also performs a bounded pairwise update to a
compact linear path model stored in `preferences.zo`. If the supplied path is
not among the matched database candidates, the command records the query
preference but reports that no model update occurred. The model is inactive
until explicit feedback supplies a preference signal, so ordinary queries keep
the existing lazy comparator cost. Preference lookup and model inference are
in-process and perform no additional filesystem work. Lookup indexes are built only
for query strings actually requested, rather than duplicating every stored preference
on opening the file. Saves serialize borrowed entries using the unchanged wire format.

With or without an active model, candidates are first divided into these hard classes:

```text
exact whole basename > exact basename literal > exact ancestor literal
> basename typo/compound > ancestor typo/fragmented
```

Within each class, fuzzy-rank stages 1 through 10 remain hard lexical guards:
exact evidence, alignment, token order, segment, and position must all tie before
query preference or the model is consulted. All eligible members of a tie group
participate; model scores are cached once per candidate and are not computed at
all when the model is inactive. This prevents feedback for one query from
allowing a weak typo, ancestor, or fragmented match to displace structurally
stronger evidence for another query.

Feedback training uses the same hard groups. Candidates that the model could
never reorder at inference time are excluded from its pairwise updates, so a
correction cannot teach a global weight from an irrelevant lexical mismatch.
The no-model path uses the same match-class and lexical prefix before continuing
through the deterministic comparator, keeping baseline and personalized ranking
semantically consistent.

Within a hard tie group, an exact query-to-path preference remains authoritative.
The global linear model is instead applied as a bounded residual of at most
`0.5` around log-frecency. It can alter close decisions but cannot use sparse
feedback to overturn a large established usage difference in an unrelated
query. A decisive explicit preference or model score also resolves a typo tie;
ambiguity is checked after personalization, not against pre-feedback keys.

Interactive `zi` / `cdi` rows are displayed as:

```text
<frecency> c=<core cost> s=<segment> p=<position> i=<insertions> <path>
```

Queries are deliberately database-only: they perform no metadata, canonicalize,
symlink, mount, or existence operation on candidate paths. This is an
architectural invariant, not an interactive-mode optimization, and prevents an
unselected path from waking a cold disk. A stale database entry can therefore be
returned. The Fish integration first attempts the selected destination. Only if
that `cd` fails does it check that same path with the hidden `__check-missing`
command. A missing/non-directory destination is excluded for this invocation
and the query is retried; permission and other errors remain errors. Failed
destinations are not deleted from the database, because a removable mount may
be temporarily unavailable. Permanently stale entries can be removed explicitly
with `zoxide remove PATH`. Other shells still report their normal `cd` error.
`query --exclude PATH` can be repeated to support these retries. `--all` remains
accepted for compatibility but does not change the database-only policy.

The default `zi` filesystem preview is hidden: press **Ctrl-P** to request it.
Opening the picker does not run `ls` on its highlighted path. Custom
`_ZO_FZF_OPTS`/fzf preview commands can still perform filesystem I/O, and a final
`cd` to a destination on a sleeping disk necessarily accesses that disk.
Keep `db.zo` and `preferences.zo` on local storage if queries must not wake a disk.

- `s`, `p`, and `i` expose the path-specific ranking inputs.
- The display order does not change the comparator hierarchy above.
- Exact rows show `c=0`; typo rows show their weighted core cost.

## Installation

zoxide can be installed in 4 easy steps:

1. **Install binary**

   zoxide runs on most major platforms. If your platform isn't listed below,
   please [open an issue][issues].

   <details>
   <summary>Linux / WSL</summary>

   > The recommended way to install zoxide is via the install script:
   >
   > ```sh
   > curl -sSfL https://raw.githubusercontent.com/ajeetdsouza/zoxide/main/install.sh | sh
   > ```
   >
   > Or, you can use a package manager:
   >
   > | Distribution        | Repository                  | Instructions                                                                                          |
   > | ------------------- | --------------------------- | ----------------------------------------------------------------------------------------------------- |
   > | **_Any_**           | **[crates.io]**             | `cargo install zoxide --locked`                                                                       |
   > | _Any_               | [asdf]                      | `asdf plugin add zoxide https://github.com/nyrst/asdf-zoxide.git` <br /> `asdf install zoxide latest` |
   > | _Any_               | [conda-forge]               | `conda install -c conda-forge zoxide`                                                                 |
   > | _Any_               | [guix]                      | `guix install zoxide`                                                                                 |
   > | _Any_               | [Linuxbrew]                 | `brew install zoxide`                                                                                 |
   > | _Any_               | [nixpkgs]                   | `nix-env -iA nixpkgs.zoxide`                                                                          |
   > | Alpine Linux 3.13+  | [Alpine Linux Packages]     | `apk add zoxide`                                                                                      |
   > | Arch Linux          | [Arch Linux Extra]          | `pacman -S zoxide`                                                                                    |
   > | ~Debian~[^1]    | ~[Debian Packages]~         | ~`apt install zoxide`~                                                                                    |
   > | Devuan 4.0+         | [Devuan Packages]           | `apt install zoxide`                                                                                  |
   > | Exherbo Linux       | [Exherbo packages]          | `cave resolve -x repository/rust` <br /> `cave resolve -x zoxide`                                     |
   > | Fedora 32+          | [Fedora Packages]           | `dnf install zoxide`                                                                                  |
   > | Gentoo              | [Gentoo Packages]           | `emerge app-shells/zoxide`                                                                            |
   > | Manjaro             |                             | `pacman -S zoxide`                                                                                    |
   > | openSUSE Tumbleweed | [openSUSE Factory]          | `zypper install zoxide`                                                                               |
   > | ~Parrot OS~[^1]     |                             | ~`apt install zoxide`~                                                                                |
   > | ~Raspbian~[^1]  | ~[Raspbian Packages]~       | ~`apt install zoxide`~                                                                                    |
   > | Rhino Linux         | [Pacstall Packages]         | `pacstall -I zoxide-deb`                                                                              |
   > | Slackware 15.0+     | [SlackBuilds]               | [Instructions][slackbuilds-howto]                                                                     |
   > | Solus               | [Solus Packages]            | `eopkg install zoxide`                                                                                |
   > | ~Ubuntu~[^1]        | ~[Ubuntu Packages]~         | ~`apt install zoxide`~                                                                                |
   > | Void Linux          | [Void Linux Packages]       | `xbps-install -S zoxide`                                                                              |

   </details>

   <details>
   <summary>macOS</summary>

   > To install zoxide, use a package manager:
   >
   > | Repository      | Instructions                                                                                          |
   > | --------------- | ----------------------------------------------------------------------------------------------------- |
   > | **[crates.io]** | `cargo install zoxide --locked`                                                                       |
   > | **[Homebrew]**  | `brew install zoxide`                                                                                 |
   > | [asdf]          | `asdf plugin add zoxide https://github.com/nyrst/asdf-zoxide.git` <br /> `asdf install zoxide latest` |
   > | [conda-forge]   | `conda install -c conda-forge zoxide`                                                                 |
   > | [MacPorts]      | `port install zoxide`                                                                                 |
   > | [nixpkgs]       | `nix-env -iA nixpkgs.zoxide`                                                                          |
   >
   > Or, run this command in your terminal:
   >
   > ```sh
   > curl -sSfL https://raw.githubusercontent.com/ajeetdsouza/zoxide/main/install.sh | sh
   > ```

   </details>

   <details>
   <summary>Windows</summary>

   > zoxide works with PowerShell, as well as shells running in Cygwin, Git
   > Bash, and MSYS2.
   >
   > The recommended way to install zoxide is via `winget`:
   >
   > ```sh
   > winget install ajeetdsouza.zoxide
   > ```
   >
   > Or, you can use an alternative package manager:
   >
   > | Repository      | Instructions                          |
   > | --------------- | ------------------------------------- |
   > | **[crates.io]** | `cargo install zoxide --locked`       |
   > | [Chocolatey]    | `choco install zoxide`                |
   > | [conda-forge]   | `conda install -c conda-forge zoxide` |
   > | [Scoop]         | `scoop install zoxide`                |
   >
   > If you're using Cygwin, Git Bash, or MSYS2, you can also use the install script:
   >
   > ```sh
   > curl -sSfL https://raw.githubusercontent.com/ajeetdsouza/zoxide/main/install.sh | sh
   > ```

   </details>

   <details>
   <summary>BSD</summary>

   > To install zoxide, use a package manager:
   >
   > | Distribution  | Repository      | Instructions                    |
   > | ------------- | --------------- | ------------------------------- |
   > | **_Any_**     | **[crates.io]** | `cargo install zoxide --locked` |
   > | DragonFly BSD | [DPorts]        | `pkg install zoxide`            |
   > | FreeBSD       | [FreshPorts]    | `pkg install zoxide`            |
   > | NetBSD        | [pkgsrc]        | `pkgin install zoxide`          |
   >
   > Or, run this command in your terminal:
   >
   > ```sh
   > curl -sS https://raw.githubusercontent.com/ajeetdsouza/zoxide/main/install.sh | bash
   > ```

   </details>

   <details>
   <summary>Android</summary>

   > To install zoxide, use a package manager:
   >
   > | Repository | Instructions         |
   > | ---------- | -------------------- |
   > | [Termux]   | `pkg install zoxide` |
   >
   > Or, run this command in your terminal:
   >
   > ```sh
   > curl -sS https://raw.githubusercontent.com/ajeetdsouza/zoxide/main/install.sh | bash
   > ```

   </details>

2. **Setup zoxide on your shell**

   To start using zoxide, add it to your shell.

   <details>
   <summary>Bash</summary>

   > Add this to the <ins>**end**</ins> of your config file (usually `~/.bashrc`):
   >
   > ```sh
   > eval "$(zoxide init bash)"
   > ```

   </details>

   <details>
   <summary>Elvish</summary>

   > Add this to the <ins>**end**</ins> of your config file (usually `~/.elvish/rc.elv`):
   >
   > ```sh
   > eval (zoxide init elvish | slurp)
   > ```
   >
   > **Note:**
   > zoxide only supports elvish v0.18.0 and above.

   </details>

   <details>
   <summary>Fish</summary>

   > Add this to the <ins>**end**</ins> of your config file (usually
   > `~/.config/fish/config.fish`):
   >
   > ```sh
   > zoxide init fish | source
   > ```

   </details>

   <details>
   <summary>Nushell</summary>

   > Add this to the <ins>**end**</ins> of your env file (find it by running `$nu.env-path`
   > in Nushell):
   >
   > ```sh
   > zoxide init nushell | save -f ~/.zoxide.nu
   > ```
   >
   > Now, add this to the <ins>**end**</ins> of your config file (find it by running
   > `$nu.config-path` in Nushell):
   >
   > ```sh
   > source ~/.zoxide.nu
   > ```
   >
   > **Note:**
   > zoxide only supports Nushell v0.89.0+.

   </details>

   <details>
   <summary>PowerShell</summary>

   > Add this to the <ins>**end**</ins> of your config file (find it by running
   > `echo $profile` in PowerShell):
   >
   > ```powershell
   > Invoke-Expression (& { (zoxide init powershell | Out-String) })
   > ```

   </details>

   <details>
   <summary>Tcsh</summary>

   > Add this to the <ins>**end**</ins> of your config file (usually `~/.tcshrc`):
   >
   > ```sh
   > zoxide init tcsh > ~/.zoxide.tcsh
   > source ~/.zoxide.tcsh
   > ```

   </details>

   <details>
   <summary>Xonsh</summary>

   > Add this to the <ins>**end**</ins> of your config file (usually `~/.xonshrc`):
   >
   > ```python
   > execx($(zoxide init xonsh), 'exec', __xonsh__.ctx, filename='zoxide')
   > ```

   </details>

   <details>
   <summary>Zsh</summary>

   > Add this to the <ins>**end**</ins> of your config file (usually `~/.zshrc`):
   >
   > ```sh
   > eval "$(zoxide init zsh)"
   > ```
   >
   > For completions to work, the above line must be added _after_ `compinit` is
   > called. You may have to rebuild your completions cache by running
   > `rm ~/.zcompdump*; compinit`.

   </details>

   <details>
   <summary>Any POSIX shell</summary>

   > Add this to the <ins>**end**</ins> of your config file:
   >
   > ```sh
   > eval "$(zoxide init posix --hook prompt)"
   > ```

   </details>

   > **Note:**
   > [Warp] provides its own completions, so `Space+Tab` completions are not
   > supported there.

3. **Install fzf** <sup>(optional)</sup>

   [fzf] is a command-line fuzzy finder, used by zoxide for completions /
   interactive selection. It can be installed from [here][fzf-installation].

   > **Note:**
   > The minimum supported fzf version is v0.51.0.

4. **Import your data** <sup>(optional)</sup>

   If you currently use any of these plugins, you may want to import your data
   into zoxide. The data file is auto-detected using each plugin's standard
   conventions.

   ```sh
   zoxide import <plugin>
   ```

   | Plugin     | Command                   |
   | ---------- | ------------------------- |
   | atuin      | `zoxide import atuin`     |
   | autojump   | `zoxide import autojump`  |
   | fasd       | `zoxide import fasd`      |
   | z          | `zoxide import z`         |
   | z.lua      | `zoxide import z.lua`     |
   | zsh-z      | `zoxide import zsh-z`     |

## Configuration

### Flags

When calling `zoxide init`, the following flags are available:

- `--cmd`
  - Changes the prefix of the `z` and `zi` commands.
  - `--cmd j` would change the commands to (`j`, `ji`).
  - `--cmd cd` would replace the `cd` command.
- `--hook <HOOK>`
  - Changes how often zoxide increments a directory's score:

    | Hook            | Description                       |
    | --------------- | --------------------------------- |
    | `none`          | Never                             |
    | `prompt`        | At every shell prompt             |
    | `pwd` (default) | Whenever the directory is changed |

- `--no-cmd`
  - Prevents zoxide from defining the `z` and `zi` commands.
  - These functions will still be available in your shell as `__zoxide_z` and
    `__zoxide_zi`, should you choose to redefine them.

### Environment variables

Environment variables[^2] can be used for configuration. They must be set before
`zoxide init` is called.

- `_ZO_DATA_DIR`
  - Specifies the directory in which the database is stored.
  - The default value varies across OSes:

    | OS          | Path                                     | Example                                    |
    | ----------- | ---------------------------------------- | ------------------------------------------ |
    | Linux / BSD | `$XDG_DATA_HOME` or `$HOME/.local/share` | `/home/alice/.local/share`                 |
    | macOS       | `$HOME/Library/Application Support`      | `/Users/Alice/Library/Application Support` |
    | Windows     | `%LOCALAPPDATA%`                         | `C:\Users\Alice\AppData\Local`             |

- `_ZO_ECHO`
  - When set to 1, `z` will print the matched directory before navigating to
    it.
- `_ZO_EXCLUDE_DIRS`
  - Excludes the specified directories from the database.
  - This is provided as a list of [globs][glob], separated by OS-specific
    characters:

    | OS                  | Separator | Example                 |
    | ------------------- | --------- | ----------------------- |
    | Linux / macOS / BSD | `:`       | `$HOME:$HOME/private/*` |
    | Windows             | `;`       | `$HOME;$HOME/private/*` |

  - By default, this is set to `"$HOME"`.
- `_ZO_FZF_OPTS`
  - Custom options to pass to [fzf] during interactive selection. See
    [`man fzf`][fzf-man] for the list of options.
- `_ZO_MAXAGE`
  - Configures the [aging algorithm][algorithm-aging], which limits the maximum
    number of entries in the database.
  - By default, this is set to 10000.
- `_ZO_RESOLVE_SYMLINKS`
  - When set to 1, `z` will resolve symlinks before adding directories to the
    database.

## Third-party integrations

| Application           | Description                                  | Plugin                     |
| --------------------- | -------------------------------------------- | -------------------------- |
| [aerc]                | Email client                                 | Natively supported         |
| [alfred]              | macOS launcher                               | [alfred-zoxide]            |
| [clink]               | Improved cmd.exe for Windows                 | [clink-zoxide]             |
| [emacs]               | Text editor                                  | [zoxide.el]                |
| [felix]               | File manager                                 | Natively supported         |
| [joshuto]             | File manager                                 | Natively supported         |
| [lf]                  | File manager                                 | See the [wiki][lf-wiki]    |
| [nnn]                 | File manager                                 | [nnn-autojump]             |
| [ranger]              | File manager                                 | [ranger-zoxide]            |
| [raycast]             | macOS launcher                               | [raycast-zoxide]           |
| [rfm]                 | File manager                                 | Natively supported         |
| [sesh]                | `tmux` session manager                       | Natively supported         |
| [telescope.nvim]      | Fuzzy finder for Neovim                      | [telescope-zoxide]         |
| [tmux-session-wizard] | `tmux` session manager                       | Natively supported         |
| [tmux-sessionx]       | `tmux` session manager                       | Natively supported         |
| [vim] / [neovim]      | Text editor                                  | [zoxide.vim]               |
| [xplr]                | File manager                                 | [zoxide.xplr]              |
| [xxh]                 | Transports shell configuration over SSH      | [xxh-plugin-prerun-zoxide] |
| [yazi]                | File manager                                 | Natively supported         |
| [zabb]                | Finds the shortest possible query for a path | Natively supported         |
| [zesh]                | `zellij` session manager                     | Natively supported         |
| [zsh-autocomplete]    | Realtime completions for zsh                 | Natively supported         |

[^1]:
    Debian / Ubuntu derivatives update their packages very slowly. If you're
    using one of these distributions, consider using the install script instead.

[^2]:
    If you're not sure how to set an environment variable on your shell, check
    out the [wiki][wiki-env].

[aerc]: https://github.com/rjarry/aerc
[alfred]: https://www.alfredapp.com/
[alfred-zoxide]: https://github.com/yihou/alfred-zoxide
[algorithm-aging]: https://github.com/ajeetdsouza/zoxide/wiki/Algorithm#aging
[algorithm-matching]: https://github.com/ajeetdsouza/zoxide/wiki/Algorithm#matching
[alpine linux packages]: https://pkgs.alpinelinux.org/packages?name=zoxide
[arch linux extra]: https://archlinux.org/packages/extra/x86_64/zoxide/
[asdf]: https://github.com/asdf-vm/asdf
[builtwithnix-badge]: https://img.shields.io/badge/builtwith-nix-7d81f7?logo=nixos&logoColor=white&style=flat-square
[builtwithnix]: https://builtwithnix.org/
[chocolatey]: https://community.chocolatey.org/packages/zoxide
[clink-zoxide]: https://github.com/shunsambongi/clink-zoxide
[clink]: https://github.com/mridgers/clink
[conda-forge]: https://anaconda.org/conda-forge/zoxide
[crates.io-badge]: https://img.shields.io/crates/v/zoxide?logo=rust&logoColor=white&style=flat-square
[crates.io]: https://crates.io/crates/zoxide
[debian packages]: https://packages.debian.org/stable/admin/zoxide
[exherbo packages]: https://gitlab.exherbo.org/exherbo/rust/-/tree/master/packages/sys-apps/zoxide
[devuan packages]: https://pkginfo.devuan.org/cgi-bin/package-query.html?c=package&q=zoxide
[downloads-badge]: https://img.shields.io/github/downloads/ajeetdsouza/zoxide/total?logo=github&logoColor=white&style=flat-square
[dports]: https://github.com/DragonFlyBSD/DPorts/tree/master/sysutils/zoxide
[emacs]: https://www.gnu.org/software/emacs/
[fedora packages]: https://src.fedoraproject.org/rpms/rust-zoxide
[felix]: https://github.com/kyoheiu/felix
[freshports]: https://www.freshports.org/sysutils/zoxide/
[fzf-installation]: https://github.com/junegunn/fzf#installation
[fzf-man]: https://manpages.ubuntu.com/manpages/en/man1/fzf.1.html
[fzf]: https://github.com/junegunn/fzf
[gentoo packages]: https://packages.gentoo.org/packages/app-shells/zoxide
[glob]: https://man7.org/linux/man-pages/man7/glob.7.html
[guix]: https://packages.guix.gnu.org/packages/zoxide/
[homebrew]: https://formulae.brew.sh/formula/zoxide
[issues]: https://github.com/ajeetdsouza/zoxide/issues/new
[joshuto]: https://github.com/kamiyaa/joshuto
[lf]: https://github.com/gokcehan/lf
[lf-wiki]: https://github.com/gokcehan/lf/wiki/Integrations#zoxide
[linuxbrew]: https://formulae.brew.sh/formula-linux/zoxide
[macports]: https://ports.macports.org/port/zoxide/summary
[neovim]: https://github.com/neovim/neovim
[nixpkgs]: https://github.com/NixOS/nixpkgs/blob/master/pkgs/by-name/zo/zoxide/package.nix
[nnn-autojump]: https://github.com/jarun/nnn/blob/master/plugins/autojump
[nnn]: https://github.com/jarun/nnn
[opensuse factory]: https://build.opensuse.org/package/show/openSUSE:Factory/zoxide
[pacstall packages]: https://pacstall.dev/packages/zoxide-deb
[pkgsrc]: https://pkgsrc.se/sysutils/zoxide
[ranger-zoxide]: https://github.com/jchook/ranger-zoxide
[ranger]: https://github.com/ranger/ranger
[raspbian packages]: https://archive.raspbian.org/raspbian/pool/main/r/rust-zoxide/
[raycast]: https://www.raycast.com/
[raycast-zoxide]: https://www.raycast.com/mrpunkin/raycast-zoxide
[releases]: https://github.com/ajeetdsouza/zoxide/releases
[rfm]: https://github.com/dsxmachina/rfm
[scoop]: https://github.com/ScoopInstaller/Main/tree/master/bucket/zoxide.json
[sesh]: https://github.com/joshmedeski/sesh
[slackbuilds]: https://slackbuilds.org/repository/15.0/system/zoxide/
[slackbuilds-howto]: https://slackbuilds.org/howto/
[solus packages]: https://github.com/getsolus/packages/tree/main/packages/z/zoxide/
[telescope-zoxide]: https://github.com/jvgrootveld/telescope-zoxide
[telescope.nvim]: https://github.com/nvim-telescope/telescope.nvim
[termux]: https://github.com/termux/termux-packages/tree/master/packages/zoxide
[tmux-session-wizard]: https://github.com/27medkamal/tmux-session-wizard
[tmux-sessionx]: https://github.com/omerxx/tmux-sessionx
[tutorial]: contrib/tutorial.webp
[ubuntu packages]: https://packages.ubuntu.com/jammy/zoxide
[vim]: https://github.com/vim/vim
[void linux packages]: https://github.com/void-linux/void-packages/tree/master/srcpkgs/zoxide
[warp]: https://www.warp.dev
[wiki-env]: https://github.com/ajeetdsouza/zoxide/wiki/HOWTO:-set-environment-variables "HOWTO: set environment variables"
[xplr]: https://github.com/sayanarijit/xplr
[xxh-plugin-prerun-zoxide]: https://github.com/xxh/xxh-plugin-prerun-zoxide
[xxh]: https://github.com/xxh/xxh
[yazi]: https://github.com/sxyazi/yazi
[zabb]: https://github.com/Mellbourn/zabb
[zesh]: https://github.com/roberte777/zesh
[zoxide.el]: https://gitlab.com/Vonfry/zoxide.el
[zoxide.vim]: https://github.com/nanotee/zoxide.vim
[zoxide.xplr]: https://github.com/sayanarijit/zoxide.xplr
[zsh-autocomplete]: https://github.com/marlonrichert/zsh-autocomplete
