# Moon Shell in Blood

Programs of Moon Shell rewritten from Rust to [Blood](https://github.com/anomalyco/blood), one at a time.
Blood is an early pre-alpha and its Windows support is experimental, so **the Rust programs are still the ones that are built
into `MoonShell.exe`**. A port replaces its Rust program only when CI shows that both behave the same.

| Program | Rust | Blood | State |
|---|---|---|---|
| purge | `plugins/purge` | `blood/purge` | whole program; CI compares its dry runs with the Rust one |

## Work on it

1. Install Blood 0.0.30 (the version in `package.blood`). On Windows it also needs LLVM (Clang 16 or later) and the MSVC build tools.
2. In the program's folder: `blood test`, `blood check`, `blood lint`. Tests use a made-up Windows and run on any system.
3. On Windows: `powershell -ExecutionPolicy Bypass -File scripts\check-blood.ps1` builds the program and compares it with the Rust one.

`blood guide` and `skills/blood` in the Blood repository explain the language.
