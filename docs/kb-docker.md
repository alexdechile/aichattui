# kb-docker — Docker & Contenedores

**Fuentes:** docs.docker.com, Dockerfile reference, Compose specification

## Reglas clave

1. **Multi-stage builds**: Siempre separar build de runtime. La imagen final debe llevar solo lo necesario.
2. **No correr como root**: Usar `USER` no-root en el Dockerfile.
3. **Imágenes base mínimas**: Preferir `alpine` o `distroless` sobre `ubuntu` o `debian` a menos que haya dependencia específica.
4. **Un proceso por contenedor**: No meter múltiples servicios en un mismo contenedor.
5. **`.dockerignore`**: Excluir `node_modules`, `target/`, `.git`, `__pycache__`.
6. **Etiquetado semántico**: Usar tags como `v1.2.3`, `latest` solo para desarrollo local.
7. **No exponer el daemon**: No montar `/var/run/docker.sock` a menos que sea estrictamente necesario.

## Patrones de Dockerfile

### Multi-stage (Rust)

```dockerfile
FROM rust:1.85-alpine AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
RUN cargo fetch
COPY src/ src/
RUN cargo build --release

FROM alpine:3.21
COPY --from=builder /app/target/release/app /usr/local/bin/
USER 1000:1000
CMD ["app"]
```

### Multi-stage (Node.js)

```dockerfile
FROM node:22-alpine AS build
WORKDIR /app
COPY package*.json ./
RUN npm ci
COPY . .
RUN npm run build

FROM node:22-alpine AS runtime
WORKDIR /app
COPY --from=build /app/dist ./dist
COPY --from=build /app/node_modules ./node_modules
USER node
CMD ["node", "dist/index.js"]
```

### Python con virtualenv

```dockerfile
FROM python:3.12-slim AS builder
COPY requirements.txt .
RUN pip install --user -r requirements.txt

FROM python:3.12-slim
COPY --from=builder /root/.local /root/.local
COPY app/ /app
WORKDIR /app
ENV PATH=/root/.local/bin:$PATH
USER 1000
CMD ["python", "main.py"]
```

## Docker Compose

```yaml
services:
  app:
    build: .
    ports: ["8080:8080"]
    environment:
      - DB_HOST=db
      - RUST_LOG=info
    depends_on:
      db:
        condition: service_healthy
    healthcheck:
      test: ["CMD", "curl", "-f", "http://localhost:8080/health"]
      interval: 30s
      retries: 3

  db:
    image: postgres:17-alpine
    volumes:
      - pgdata:/var/lib/postgresql/data
    environment:
      POSTGRES_DB: app
      POSTGRES_PASSWORD_FILE: /run/secrets/db_password
    healthcheck:
      test: ["CMD-SHELL", "pg_isready -U app"]
      interval: 5s

volumes:
  pgdata:

secrets:
  db_password:
    file: ./secrets/db_password.txt
```

## Comandos esenciales

| Comando | Descripción | Ejemplo |
|---|---|---|
| `docker build -t name:tag .` | Construir imagen | `docker build -t myapp:v1 .` |
| `docker run -d --name n -p 8080:80 img` | Correr contenedor | `docker run -d --name web -p 8080:80 nginx:alpine` |
| `docker compose up -d` | Levantar servicios | `docker compose -f prod.yml up -d` |
| `docker compose logs -f` | Logs en vivo | `docker compose logs -f app` |
| `docker exec -it cont bash` | Shell en contenedor | `docker exec -it db psql -U app` |
| `docker image prune -a` | Limpiar imágenes no usadas | `docker system prune -a --volumes` |

## Anti-patrones

- ❌ `apt-get update` sin `apt-get clean` en la misma RUN
- ❌ Copiar todo el código y después instalar dependencias (invalida caché)
- ❌ Usar `:latest` en producción
- ❌ Contraseñas hardcodeadas en el Dockerfile
- ❌ Instalar build tools en la imagen runtime
- ❌ Guardar datos de estado dentro del contenedor
