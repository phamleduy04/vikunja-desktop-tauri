## Install

- **macOS** (Apple Silicon and Intel): open the `.dmg` and drag the app to Applications. The app is not signed or notarized, so macOS blocks the first launch. Open the app once, close the warning, then go to **System Settings → Privacy & Security** and click **Open Anyway**. Alternatively run `xattr -cr "/Applications/Vikunja Desktop.app"` in Terminal.
- **Windows**: run the `-setup.exe`. If SmartScreen warns, choose **More info → Run anyway**.
- **Linux**: on Debian or Ubuntu install the `.deb` (`sudo apt install ./<file>.deb`); on Fedora or openSUSE install the `.rpm` (`sudo dnf install ./<file>.rpm`). For other distributions, make the `.AppImage` executable (`chmod +x <file>.AppImage`) and run it.

The app connects to your own Vikunja server; its version matches the Vikunja release it was built from.
