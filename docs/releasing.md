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

4. The [Release workflow](../.github/workflows/release.yml) runs the tests, builds the app and
   leaves a draft release with the download for Windows. It stops if the tag is not in `main`
   or is not the version of the app.
   The download carries `mosa-native.exe`, which is the app, and `mosa.exe`, the command for
   the terminal. The second one needs the first in the same folder.
   It also carries `THIRD-PARTY-LICENSES.txt`, with the license of every library
   inside the app. A library with a license that is not in [`about.toml`](../about.toml) stops
   the build: check that it can be used with the AGPL-3.0 before adding it there.
5. In the draft, write the title (`v0.1.0 · Name`), what the version is about, and a "What's new"
   list. Download the `.zip`, open the app and a copy of a board, and then publish it.
