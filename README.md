# Corner Coach

Corner Coach is a Rust and FLTK desktop boxing simulator with animated lessons, a virtual practice partner, timed challenges, and replay. It runs offline after the build.

## Build and run

Install Rust 1.88 or later. On Debian or Ubuntu, install the C++ linker and FLTK's desktop dependencies.

```sh
sudo apt install build-essential curl libx11-dev libxext-dev libxinerama-dev \
  libxcursor-dev libxrender-dev libxfixes-dev libxft-dev libfontconfig-dev \
  libcairo2-dev libpango1.0-dev
cargo run --locked
```

The default build uses the FLTK crate's prebuilt libraries. On platforms without a matching bundle, install CMake 3.28 or later and the platform's FLTK build dependencies, then use `cargo run --locked --no-default-features` to build FLTK from source. The app needs a graphical desktop.

On Windows, use 64-bit Rust and the MSVC C++ build tools, then run `cargo run --locked`. When cross-compiling to `x86_64-pc-windows-gnu` with MinGW, add `--no-default-features` and configure CMake and the Rust linker for the same MinGW toolchain to build FLTK against that toolchain.

## First session

1. In **Learn**, play **Slip & straight** in **Stance** view. Pause or scrub the timeline to see the slip, return punch, and recovery. Try slow speed and the head-path guide.
2. Open **Drill**, pick **Slip & straight**, and start the round in **First person**. Press **E** as the partner's jab comes forward, **K** when the coach calls the counter, and **H** after the cross returns. Use **0.35x** speed to get familiar with the timing.
3. Use **Replay last rep** to review the attempt from the side. Pause, step through, or scrub the timeline. **Review missed rep** picks the latest missed attempt, and **Retry this rep** repeats that prompt in a separate practice session. Use **Back to round** to return to the original score and recordings.
4. In **Challenge**, start with **Footwork**, then try **Defense**, **Counters**, and **Mixed round**. Challenges always run at full speed. The HUD shows time, score, and streak. Clean steps and defenses earn 100 points, counters earn 150, and guard resets after a counter earn 25. Medals track the displayed goal for each stage. Bronze marks progress, silver meets the goal, and gold exceeds it by two.

### Adaptive drills, ghost replay, and timing review

- Enable **Adaptive timing** in **Drill** before starting. Two similar misses within the last three reps adjust the next exchange. Early reactions shorten the windup, late reactions get more time, and reach errors start the next rep closer. Timed challenges keep their selected difficulty.
- Open **Review missed rep** to compare it with a cyan ghost. The app uses your latest matching clean rep from this round when available and a simulated coach example otherwise. The timelines align at contact or the step cue. The side panel lists the time of each event, and **Hide ghost** shows the recorded rep by itself.
- Choose **Timing heatmap** during or after a session. Each row shows the count of early, late, and out-of-range results for one attack or footwork. Opening the heatmap pauses training.
- In replay, scrub to the first and last frame you want to practice and use **Set in** and **Set out**. **Loop** repeats the marked range. **F8** starts a practice attempt at its first frame with the original partner timing and earlier movements restored. Use **Back to round** to return to the marked replay.

### Spoken coach

Turn on **Spoken coach** in the right panel to hear lesson instructions, short drill cues such as “slip left” or “cross,” and replay feedback. The app remembers your choice. Pausing a live drill stops queued speech.

The Windows executable contains 26 ready-to-play WAV cues. Short calls such as “Slip left,” “Cross,” and “Back to guard” play directly from the executable. Longer instructions use the local System.Speech voice through Windows PowerShell. On Linux, install eSpeak NG with `sudo apt install espeak-ng`, then restart Corner Coach. macOS uses the built-in `say` command. Speech runs locally. The original WAVs and their phrase list are in `assets/voice/`.

## Controls

| Keys | Actions |
| --- | --- |
| Space | Play, pause, or resume |
| Enter | Activate a focused button |
| F6 / F7 | Mark the start or end of a replay segment |
| F8 | Retry the selected segment or the whole replay |
| 1 / 2 / 3 / 4 | First person, left side, right side, stance |
| J / K | Jab, cross |
| U / I | Lead hook, rear hook |
| N / M | Lead uppercut, rear uppercut |
| W / S | Forward, back |
| A / D / F | Step lead side, step rear side, pivot |
| Q / E | Slip lead side, slip rear side |
| Z / C / H | Bob, weave, high guard |

Select **Remap keys** to change the letter bindings. Lead and rear inputs follow the selected stance, so changing to southpaw mirrors the movement with the same controls. **Reduced motion** keeps the first-person viewpoint steady while the gloves animate.

The app saves its profile under `$XDG_STATE_HOME/boxingtrainer/profile.json` or `~/.local/state/boxingtrainer/profile.json` on Linux, and under `%APPDATA%\boxingtrainer\profile.json` on Windows. Round records and settings are local. Replay is available for the active session. If the profile cannot be read, the app preserves it and displays the error. Correct the profile or move it aside to start a fresh one.

## Checks

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
python -B -m unittest discover -s tools
```


## Desktop builds

The [desktop workflow](.github/workflows/desktop.yml) runs formatting, Clippy, tests, a launch smoke test, and a release build on Linux x86-64 and Windows x64. The release jobs upload an archive and a SHA-256 checksum after normal and 1.5× startup checks. A separate Linux job runs the test suite on Rust 1.88. Tick-stamped inputs and expected scoring boundaries are recorded in `tests/fixtures/replay-timing.json`. To create a package locally after building, run `python tools/package.py --platform linux` or `python tools/package.py --platform windows` with Python 3.11 or later.

To measure the static ring and fighter drawing costs on a graphical desktop, run `cargo test --release --bin boxingtrainer profile_ring_rendering -- --ignored --nocapture`.
