#!/bin/bash
# Install Tauri 2 system dependencies for Linux (Ubuntu/Debian)
set -e

echo "Installing Tauri 2 system dependencies..."
sudo apt-get update
sudo apt-get install -y \
    libwebkit2gtk-4.1-dev \
    libgtk-3-dev \
    libsoup-3.0-dev \
    libjavascriptcoregtk-4.1-dev \
    libayatana-appindicator3-dev \
    librsvg2-dev \
    patchelf

echo "Done! Run 'cd src-tauri && cargo check' to verify."
