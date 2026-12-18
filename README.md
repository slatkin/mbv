## mbv

`mbv` is an mpv front-end: a Rust native window (Dioxus Native/Blitz) that shows your Emby / Audiobookshelf / RSS-feed libraries and plays and syncs them through mpv in a child process.

Full Emby client session remote control via WebSocket is also supported. `mbv` can control (and be remote-controlled by) standard Emby clients, so it also works as an Emby mpv shim, like jellyfin-mpv-shim or plex-mpv-shim: pick it under "Play on" in the Emby web or phone app and it plays in mpv.

`mbvd` uses Emby client protocols to act as a headless server (basically a headless Emby mpv shim) that can be reached over the network; I use it on a small machine attached to my stereo amp like it was mbd but serving from my Emby library. 

You can download it. It's a vibe-coded funtime hobby though, as should be obvious. And I probably have ADHD. I don't even care enough about licencing to type "MIT" on this! Danger.

Services supported: Emby, Audiobookshelf, media RSS feeds.

It requires mpv, obviously.

The `mbv` binary is distributed under GPL-3.0-or-later because it links pinwin.

![mbv GUI client](assets/screenshot-gui.png)

![mbv GUI client with the queue collapsed](assets/screenshot-gui-narrow.png)

### Instructions
You turn it on and put in some stuff and there it is.

Building from source for your own machine? `RUSTFLAGS="-C target-cpu=native" cargo build --release` tunes to your CPU instead.

### What's broken
Presumably a lot of stuff.
