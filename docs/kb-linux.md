# kb-linux — Administración Linux

**Fuentes:** man7.org, tldp.org, Arch Wiki, POSIX specification

## Reglas clave

1. **Principio de mínimos privilegios**: No usar root para tareas que no lo requieran. Preferir `sudo` granular.
2. **Permisos**: `chmod` con números octales (755/644), no letras en scripts.
3. **Filesystem Hierarchy**: Respetar `/usr/local` para software local, `/opt` para privativo, `/etc` para configs, `/var` para datos variables.
4. **Scripts portable**: Usar `#!/usr/bin/env bash` en vez de `#!/bin/bash` para portabilidad.
5. **Capturar errores**: `set -euo pipefail` al inicio de bash scripts.
6. **No parsear `ls`**: Usar globs o `find` para iterar archivos.

## Comandos esenciales

### Procesos y sistema

| Comando | Descripción | Ejemplo |
|---|---|---|
| `ps auxf` | Árbol de procesos | `ps auxf \| grep rust` |
| `htop` / `top` | Monitor interactivo | |
| `systemctl status svc` | Estado de servicio | `systemctl status nginx` |
| `journalctl -u svc -n 50 -f` | Logs de servicio | `journalctl -u docker -n 20 --no-pager` |
| `free -h` | Memoria RAM | |
| `df -h` | Disco | `df -h /var/lib/docker` |
| `du -sh *` | Tamaño por archivo/dir | `du -sh target/` |

### Red

| Comando | Descripción | Ejemplo |
|---|---|---|
| `ss -tulpn` | Puertos en escucha | `ss -tulpn \| grep 8080` |
| `ip a` | Interfaces de red | |
| `ping -c 4 host` | Test de conectividad | |
| `curl -v http://localhost:8080` | Test HTTP | |
| `tcpdump -i any port 80` | Capturar tráfico | |
| `nslookup domain` | DNS lookup | |

### Archivos y búsqueda

| Comando | Descripción | Ejemplo |
|---|---|---|
| `find . -name "*.rs" -type f` | Buscar archivos | `find /etc -name "*.conf" -type f` |
| `grep -rn "pattern" .` | Buscar en contenido | `grep -rn "TODO" src/` |
| `sed -i 's/old/new/g' file` | Reemplazar en archivo | `sed -i 's/localhost:11434/localhost:11435/g' config.yaml` |
| `awk '{print $1,$3}' log` | Procesar columnas | `awk '{print $1, $NF}' access.log` |
| `xargs -I{} cmd {}` | Pipeline paralelo | `find . -name "*.log" \| xargs -I{} gzip {}` |

### Bash scripting patterns

```bash
#!/usr/bin/env bash
set -euo pipefail

# Function con help y validación
deploy() {
    local env="${1:?Usage: deploy <env>}"
    echo "Deploying to $env..."
}
```

### Systemd service

```ini
[Unit]
Description=My Rust Service
After=network.target

[Service]
Type=simple
User=app
WorkingDirectory=/opt/app
ExecStart=/usr/local/bin/app
Restart=on-failure
RestartSec=5
Environment=RUST_LOG=info
EnvironmentFile=-/etc/app/env
LimitNOFILE=65536

[Install]
WantedBy=multi-user.target
```

## Anti-patrones

- ❌ `chmod 777` — jamás
- ❌ `apt-get install` sin `-y` en scripts no-interactivos
- ❌ Usar `eval` en bash sin sanitizar entrada
- ❌ `grep | awk | sed` cuando `awk` solo basta
- ❌ Asumir `bash` en scripts que usan sintaxis POSIX (`sh`)
- ❌ Configs duplicadas entre servicios (usar environment files)
- ❌ `kill -9` como primera opción — preferir `SIGTERM` y dar tiempo a graceful shutdown
