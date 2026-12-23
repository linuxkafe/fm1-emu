# Flatpak (skeleton)

Local build (requires `flatpak-builder` and freedesktop SDK 24.08):

```bash
flatpak install flathub org.freedesktop.Platform//24.08 org.freedesktop.Sdk//24.08 \
  org.freedesktop.Sdk.Extension.rust-stable//24.08

flatpak-builder --user --install --force-clean build-dir \
  flatpak/io.github.linuxkafe.fm1-emu.yml
```

Run:

```bash
flatpak run io.github.linuxkafe.fm1-emu
```

Notes:
- This is a **local-build skeleton**. The manifest uses `build-args: --share=network` so Cargo can fetch deps. For Flathub, vendor dependencies (`cargo vendor`) and generate offline sources.
- Audio uses PulseAudio/PipeWire socket; cpal on Linux uses ALSA internally.
- Steam Deck touch/gamepad needs raw evdev (`/dev/input`). The manifest grants `--device=all`/`--device=input`; on Steam Deck this may still be limited by sandbox permissions.
- For the Deck, the native binary + Steam shortcut remains the simplest path.
