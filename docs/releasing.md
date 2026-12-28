# Publishing a version

1. In a pull request to `dev`, set the new `version` in `crates/app/Cargo.toml` and run
   `cargo build`, so `Cargo.lock` changes too.
2. Merge `dev` into `main` with a pull request and a merge commit.
3. Tag that commit of `main` with the same version and push the tag:

   ```sh
   git fetch origin
   git tag v0.1.0 origin/main
   git push origin v0.1.0
   ```

4. The [Release workflow](../.github/workflows/release.yml) runs the tests, builds the app
   and its installer, and leaves a draft release with `mosa-native-setup.exe`. It stops if the tag
   is not in `main`, is not the version of the app, or the installer does not work.
   The installer carries `mosa-native.exe`, which is the app, and `mosa.exe`, the command for
   the terminal. The second one needs the first in the same folder.
   It also carries `THIRD-PARTY-LICENSES.txt`, with the license of every library
   inside the app. A library with a license that is not in [`about.toml`](../about.toml) stops
   the build: check that it can be used with the AGPL-3.0 before adding it there.
5. In the draft, write the title (`v0.1.0 · Name`), what the version is about, and a "What's new"
   list. Download the installer, run it over the previous version, check that your recent
   projects are still there and open a copy of a board. Then publish it: the download link of the
   README always points to the latest version.

## The installer

It is made with [Inno Setup](https://jrsoftware.org/isinfo.php) from
[`installer/mosa-native.iss`](../installer/mosa-native.iss), and takes its version from the app. To
build it on Windows, with Inno Setup 6.7 or later:

```powershell
cargo build --release
bash scripts/third-party-licenses.sh target/release/THIRD-PARTY-LICENSES.txt
& "${env:ProgramFiles(x86)}/Inno Setup 6/ISCC.exe" installer/mosa-native.iss
```

The script of the licenses needs [cargo-about](https://github.com/EmbarkStudios/cargo-about). The
result is `target/release/mosa-native-setup.exe`. Never change its `AppId`: that is how a new
version replaces the previous one.
