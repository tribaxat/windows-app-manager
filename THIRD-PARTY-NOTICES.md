# Third-party notices

The [MIT license](LICENSE) covers the project's own code. Dependencies retain their upstream terms.

The Windows packages include the following files.

| File | Contents |
| --- | --- |
| `LICENSE.txt` | Windows App Manager license |
| `ThirdPartyNotices.txt` | License texts and source links for Rust packages, shipped npm dependencies and Microsoft's Windows Package Manager |
| `WinGet-NOTICE.txt` | Additional third-party notices from the [WinGet native runtime](https://www.nuget.org/packages/Microsoft.WindowsPackageManager.InProcCom/1.30.320) |

[Write-Notices.mjs](packaging/Write-Notices.mjs) reads the locked Cargo graph for Windows x64 and production entries in the npm lockfile. The list also includes Rust build and test dependencies. The script groups identical license texts and fails if a package has no recognized notice or fallback.

The [license directory](packaging/licenses) contains the [WinGet](https://github.com/microsoft/winget-cli) license and fallback texts for [webview2-rs](https://github.com/wravery/webview2-rs), [alloc-stdlib](https://crates.io/crates/alloc-stdlib) and [selectors](https://crates.io/crates/selectors). Review these files whenever updating dependencies. Check the installer compiler's [distribution terms](https://jrsoftware.org/files/is/license.txt) when changing the installer.
