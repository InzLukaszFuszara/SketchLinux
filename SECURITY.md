# Security policy

SketchLinux is a desktop application. It opens `.skl` documents, which may come from other
people, and it can be driven by Ruby scripts. This page explains how to report a security
problem and what counts as one.

## Supported versions

SketchLinux is in early development (before 1.0). Security fixes go into the `main` branch
and into the next release. Older releases are not patched: please update to the latest
release.

| Version | Supported |
|---|---|
| `main` | yes |
| latest release (currently 0.1.x) | yes, fixed in the next release |
| older releases | no |

## Reporting a vulnerability

**Please do not report security problems in public issues, pull requests or discussions.**

Report them privately through GitHub:

1. Open the repository's **Security** tab.
2. Choose **Report a vulnerability** ([direct link](https://github.com/InzLukaszFuszara/SketchLinux/security/advisories/new)).
3. Describe the problem and, if you can, attach a file or script that reproduces it.

A good report says:

- the SketchLinux version, or the commit of `main`, and how it was installed (AppImage, Windows
  installer, from source, the Ruby gem);
- the distribution, desktop session (Wayland or X11) and GPU driver, when they matter;
- the steps to reproduce, with the smallest file or script that shows the problem;
- what an attacker gains: a crash, reading or writing files, running code, and so on.

Reproduction files may be shared privately in the advisory. Please do not attach real
customer or personal data.

## What happens next

SketchLinux is maintained by volunteers, so these are aims, not guarantees:

- we confirm that we received the report within **7 days**;
- we tell you within **30 days** whether we consider it a vulnerability and how we plan to fix it;
- we fix it, publish a release and a GitHub security advisory, and credit you in it unless you
  prefer to stay anonymous.

Please give us **90 days** from the report, or until a fixed release is out if that is sooner,
before you disclose the problem publicly. If the problem is already being exploited, tell us,
and we will try to move faster.

## Scope

**In scope:**

- **Opening a document.** A crafted `.skl` file (a zip with RON and CBOR entries, see
  [docs/file-format.md](docs/file-format.md)) or an autosave that makes SketchLinux:
  - run code;
  - read or write files outside what the user chose;
  - exhaust memory or disk out of proportion to the file's size;
  - or crash in a way that can be exploited.
- **Ruby, the native gem, packages and dependencies:**
  - the native extension of the `sketchlinux` gem, when it handles untrusted data;
  - the release packages (AppImage, Windows installer, gems), their checksums and the build pipeline in
    `.github/workflows/`;
  - vulnerable Rust or Ruby dependencies that are actually reachable from SketchLinux.

**Out of scope, by design:**

- **Ruby scripts.** A script that you run runs with your user's rights, like any program you
  start. Running an untrusted script is unsafe, just as running any untrusted program is.
- **Headless JSON-RPC mode.** `sketchlinux --headless --rpc=stdio` talks only to the process
  that started it, over standard input and output. It does not listen on the network or on a
  socket.
- **Plain crashes.** A crash on a malformed file without further impact (for example a clean
  error or a panic) is a bug; please open a normal issue for it.
- **Your system's libraries.** Problems in GTK, libadwaita, Mesa, the Vulkan loader or GPU
  drivers belong to those projects. The AppImage uses the host's Vulkan loader and drivers.

## How the project guards against problems

- Untrusted inputs are fuzzed, including the `.skl` loader, the selection query language and the
  length and POV parsers (`fuzz/`). A crash found there becomes a regression test.
- The loader limits the uncompressed size of every zip entry, against zip bombs.
- Dependencies are checked with `cargo audit` against the RustSec advisory database, and their
  licences with `cargo deny`, in the full check (run by hand and before every release).
- Code is scanned with CodeQL.
- Releases come with `SHA256SUMS`: check the file you downloaded with
  `sha256sum -c SHA256SUMS --ignore-missing`.
