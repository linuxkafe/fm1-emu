#!/bin/sh
# One-click Steam Deck installer for FM-1 synthesizer emulator
# Usage: Download this script and run: sh deck-install.sh
# It fetches the prebuilt aarch64 binary and configures Steam.

set -e

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
REPO="linuxkafe/fm1-emu"
VERSION="${FM1_DECK_VERSION:-$(curl -s https://api.github.com/repos/linuxkafe/fm1-emu/releases/latest | grep -oP '"tag_name": "\K[^"]+')}"

if [ -z "$VERSION" ]; then
    echo "Could not determine latest version."
    echo "Please set FM1_DECK_VERSION if known, or try again later."
    exit 1
fi

echo "FM-1 Deck Installer"
echo "===================="
echo "Version: $VERSION"
echo ""

# Ask user to confirm
echo "This will:"
echo "  1. Create ~/bin directory if needed"
echo "  2. Download fm1-live binary (~10MB)"
echo "  3. Set up a Steam shortcut"
echo ""
read -p "Continue? (Y/n) " -n 1 -r
echo
if [ ! "$REPLY" = "Y" ] && [ ! "$REPLY" = "y" ] && [ -n "$REPLY" ]; then
    echo "Cancelled."
    exit 0
fi

# Create bin directory
BIN_DIR="$HOME/bin"
mkdir -p "$BIN_DIR"

# Download archive
ARCHIVE_URL="https://github.com/linuxkafe/fm1-emu/releases/download/$VERSION/fm1-emu-$VERSION-linux-arm64.tar.gz"
TEMP_DIR="$(mktemp -d)"
echo "Downloading fm1-live binary..."
curl -L -o "$TEMP_DIR/archive.tar.gz" "$ARCHIVE_URL"
tar -xzf "$TEMP_DIR/archive.tar.gz" -C "$BIN_DIR"
chmod +x "$BIN_DIR/fm1-live" "$BIN_DIR/fm1-emu"

# Create launcher script
cat > "$BIN_DIR/start.sh" << 'LAUNCHER'
#!/bin/sh
# fm1-live launcher for Steam Deck
# First sync firmware catalog, then boot default (felucca)
exec "$HOME/bin/fm1-live" --fw sync
LAUNCHER
chmod +x "$BIN_DIR/start.sh"

# Create Steam shortcut
DESK_DIR="$HOME/.local/share/Steam/steamapps/common/Desktop Shortcuts"
mkdir -p "$DESK_DIR"

cat > "$DESK_DIR/fm1.desktop" << 'DESKTOP'
[Desktop Entry]
Name=FM-1
Exec=/home/deck/bin/start.sh
Icon=/home/deck/.local/share/fm1-emu/fm1-icon.png
Type=Application
Categories=Game;
DESKTOP

# Copy icon
ICON_DIR="$HOME/.local/share/fm1-emu"
mkdir -p "$ICON_DIR"
if [ -f "$SCRIPT_DIR/../share/fm1-icon.png" ]; then
    cp "$SCRIPT_DIR/../share/fm1-icon.png" "$ICON_DIR/fm1-icon.png"
fi

if [ -f "$SCRIPT_DIR/../share/fm1-banner.png" ]; then
    cp "$SCRIPT_DIR/../share/fm1-banner.png" "$ICON_DIR/fm1-banner.png"
fi

# Cleanup
rm -rf "$TEMP_DIR"

echo ""
echo "Installation complete!"
echo "  Binary: $BIN_DIR/fm1-live"
echo "  Emulator: $BIN_DIR/fm1-emu"
echo "  Launcher: $BIN_DIR/start.sh"
echo "  Steam shortcut: Desktop Shortcuts/fm1.desktop"
echo ""
echo "Next steps:"
echo "  1. Add FM-1 to Steam (Steam -> Library -> Add a Non-Steam Game)"
echo "  2. Set it as a favorite to show in gaming mode"
echo "  3. Enable touch input: sudo usermod -aG input deck (then reboot)"
echo ""
echo "For touch input on the Deck, run once:"
echo "  sudo $SCRIPT_DIR/deck-touch-acl.sh"