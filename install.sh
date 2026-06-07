#!/bin/bash
set -euo pipefail

APP="aichattui"
BIN_DIR="${HOME}/.local/bin"
APP_DIR="${HOME}/.local/share/applications"
DESKTOP_FILE="${APP_DIR}/${APP}.desktop"
ICON_DIR="${HOME}/.local/share/icons/hicolor/128x128/apps"
BIN_PATH="${BIN_DIR}/${APP}"

echo "==> Compilando ${APP} (release)..."
cargo build --release

echo "==> Instalando binario en ${BIN_PATH}..."
mkdir -p "${BIN_DIR}"
cp "target/release/${APP}" "${BIN_PATH}"
chmod +x "${BIN_PATH}"

echo "==> Generando icono..."
mkdir -p "${ICON_DIR}"
python3 << 'PYEOF'
from PIL import Image, ImageDraw, ImageFont
import os, struct

SIZE = 128
img = Image.new('RGBA', (SIZE, SIZE), (37, 99, 235, 255))
draw = ImageDraw.Draw(img)

# Rounded rectangle manually (draw filled rect with soft corners)
draw.rounded_rectangle([(0,0), (SIZE-1, SIZE-1)], radius=24, fill=(37, 99, 235, 255))

# Chat bubble shape
draw.polygon([(12, 100), (40, 80), (100, 80), (116, 100)], fill=(37, 99, 235, 255))

# White text "ai"
try:
    font = ImageFont.truetype("/usr/share/fonts/TTF/FiraCode-Regular.ttf", 48)
except:
    try:
        font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 48)
    except:
        font = ImageFont.load_default()
draw.text((SIZE-16, SIZE-20), "ai", fill=(255,255,255,255), font=font, anchor="rs")

out = os.path.expanduser("~/.local/share/icons/hicolor/128x128/apps/aichattui.png")
os.makedirs(os.path.dirname(out), exist_ok=True)
img.save(out, "PNG")
print(f"  Icono: {out}")
PYEOF
gtk-update-icon-cache -f -t "${HOME}/.local/share/icons/hicolor" 2>/dev/null || true

echo "==> Creando entrada de menú: ${DESKTOP_FILE}..."
mkdir -p "${APP_DIR}"
cat > "${DESKTOP_FILE}" << EOF
[Desktop Entry]
Version=1.0
Type=Application
Name=${APP}
GenericName=AI Chat TUI
Comment=Terminal UI for aichat — multi-model chat, sessions, file tree, code blocks
Exec=${BIN_PATH}
Icon=${APP}
Terminal=true
Categories=Utility;Development;AI;Chat;ConsoleOnly;
Keywords=chat;ai;terminal;tui;aichat;llm;
StartupNotify=false
EOF

echo "==> Actualizando base de datos de aplicaciones..."
update-desktop-database "${APP_DIR}" 2>/dev/null || true

echo ""
echo "✅ ${APP} instalado correctamente."
echo "   Binario:    ${BIN_PATH}"
echo "   Menú:       ${DESKTOP_FILE}"
echo ""
echo "Para ejecutar:"
echo "  ${BIN_PATH}"
echo "  # o desde el menú de aplicaciones (terminal)"
echo ""
echo "Para desinstalar:"
echo "  rm ${BIN_PATH} ${DESKTOP_FILE}"
echo "  rm ${ICON_DIR}/${APP}.png 2>/dev/null; true"
