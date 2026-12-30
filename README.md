# ZenMC 0.1.0 • Windows x64 preview

ZenMC manages local Minecraft servers. It is an independent native Rust desktop application built with eframe, egui and the OpenGL renderer. It uses Windows system APIs for installation, file selection, CPU affinity, memory and process control. The app contains no WebView2, browser engine or JavaScript frontend. Use Windows 10 or 11 x64 with a functioning OpenGL graphics driver.

[Download Windows x64 setup](https://github.com/amitbhai51-c/ZenMC/releases/download/v0.1.0/ZenMC-Setup-x64.exe) · [Release notes](https://github.com/amitbhai51-c/ZenMC/releases/tag/v0.1.0)

![ZenMC home screen](previews/home.png)

<details>
<summary>View setup and server controls</summary>

![Software selection](previews/choose.png)
![Memory and CPU](previews/specs.png)
![Console](previews/console.png)
![Utilization](previews/utilization.png)

</details>

## Start here

1. Open the setup EXE and select **Install and open ZenMC**. Setup installs for this Windows account under `%LOCALAPPDATA%\Programs\ZenMC`, adds a Start menu shortcut and starts the app. No administrative install is required. The preview is unsigned.
2. Click **Create Server**. Enter a unique name, pick the category, software, version and Java runtime, then select **Next**. Versions come from project feeds. Internet access is required for downloads. A missing release or an inaccessible source can cause installation to fail.
3. Choose RAM and CPU threads. Read the linked Minecraft EULA and check the box only if you agree. ZenMC writes eula.txt for applicable servers after your choice. Click **Create Server** and open the server card to check progress or retry.
4. Select **Start server**. Watch the console for the server's own ready message. Running indicates a live process. Some servers fetch additional libraries on the first launch. Enter commands without the leading slash.
5. For a standard Java server, use **Network** to see the port from server.properties. The default bind address is 127.0.0.1. Use 0.0.0.0 only if you want to listen on all interfaces. ZenMC does not change firewall or router settings. A proxy, native engine or custom server can use a different configuration and may listen on external interfaces by default. Open **Files** to inspect its settings.
6. Stop before backups, restoring or editing settings. **Backups** stores ZIP files outside the server folder. Restore retains the old folder beside the active files under a previous- name. **Settings** lets you archive a server. To return an archive, close ZenMC and move its profile folder from archive back to servers under a unique name. The uninstaller keeps server data and Java.

## Coverage

- 31 choices across five categories. Automatic download adapters cover Paper, Purpur, Pufferfish, Folia, Leaves, Canvas, DivineMC, Leaf, Forge (1.18+), NeoForge, Fabric, Quilt, SpongeVanilla, SpongeForge, Mohist, Arclight, Cardboard, Magma, Kettle, Velocity, BungeeCord, Waterfall, GeyserMC Standalone, Glowstone, Cleanstone, Cuberite and Pumpkin. Versions can be project versions, build numbers or branches. Some adapters prefer a stable build and fall back to a development build. Older assets and external dependencies can disappear. The Cleanstone and Kettle release lists responded during development, but sample asset requests returned HTTP 503.
- Minestom, Travertine, LavaBukkit and Lava require your own runnable JAR or a direct public HTTPS link. For Minestom use a compiled application with a Main-Class. Other Java profiles also support custom JARs. Only the selected JAR is copied, so place any external dependencies in Files before starting. Cuberite and Pumpkin also accept a local Windows executable. Use only trusted software. Programs, mods and plugins run with your Windows privileges. ZenMC is not a sandbox.
- Adoptium Temurin HotSpot downloads are checked against the package SHA-256. Java 21 through 25 are available, plus 8 and 17 for older servers. Java 22 through 24 are archived feature releases. Check compatibility with the selected build. Automatic choices are suggestions. A single managed installation per major version is shared by profiles. The machine-wide Java installation and PATH are left alone.
- Java heap uses a small initial allocation and the selected maximum. Process memory includes JVM overhead. CPU allocation constrains logical processor affinity, and Java receives ActiveProcessorCount. Different servers can share the same processors. Native profiles use a Windows job memory limit. A normal close sends a shutdown command, waits for servers and active work, and then exits. Force stop can result in lost world changes.
- Live utilization shows process RAM, CPU relative to allocated processors, server directory size and TPS from supported English console lines. Automatic tps commands are enabled for common Paper forks and configurable in Startup. A missing or stale value is shown as unavailable. On a region-threaded server a single global TPS may not exist.
- The local panel includes command controls, file access through Windows Explorer, network settings, backups, startup settings, one repeating command per running server, player commands, activity and profile settings. It has no remote hosting panel, remote subusers, SFTP daemon or database provisioning. Proxy routing, Floodgate and custom server-specific settings require separate configuration.

## Files and performance

Data lives under `%LOCALAPPDATA%\ZenMC`. Each server profile has profile.json, files, backups and an activity log. Failed loader installations can have an installer.log. Click the top-right status for a scan summary and the data folder.

On each launch a background worker checks the installed executable against its setup-time digest, verifies managed Java manifests and reads each installed server's active files. Pinned software is checked against installation-time hashes. Additional JARs are checked for a readable ZIP directory. A profile scan reports its first error. This cannot validate the game contents of a world or detect all configuration mistakes. Archives, temporary files and backups are outside that scan. The app waits for the scan before starting a server. Large worlds can take time to read.

The idle interface is event driven. The console keeps 1,200 recent lines in memory. Process samples are spaced about 1.5 seconds apart, and disk totals are refreshed on the utilization screen at most once every 30 seconds. Resource usage and game performance have not been benchmarked on Windows.

## Build and tests

Use Rust 1.90 or a compatible newer stable compiler. In an x64 Visual Studio Developer PowerShell with Windows SDK and MSVC, run `./build-windows.ps1`. It builds the app and embeds it in the Rust installer. For the Linux to Windows GNU cross-build used for this release, install the x86_64-pc-windows-gnu Rust target, MinGW-w64 GCC and windres, then run

```sh
cargo build --locked --release --target x86_64-pc-windows-gnu --bin zenmc
export ZENMC_EXE="$PWD/target/x86_64-pc-windows-gnu/release/zenmc.exe"
cargo build --locked --release --target x86_64-pc-windows-gnu --features installer --bin setup
```

Run `cargo test --locked --bin zenmc` for offline tests. The console subprocess test uses a Unix test process. The optional archive test uses a Windows Temurin 21 ZIP named jre21.zip and Paper 1.21.11 named paper.jar. Set ZENMC_FIXTURES to their absolute directory and add `-- --include-ignored` to the test command. Set ZENMC_RENDER to an existing output directory to render test screens without a desktop. Test data and third-party server binaries are excluded from this package.

The build and automated checks ran on Linux. A native Windows installation, live server session and every upstream download remain unverified. User-supplied logo included. Inter font license is in assets/OFL.txt. Dependencies are pinned in Cargo.lock.

