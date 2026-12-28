# UwUDash

> **Archiviert.** UwUDash wird nicht weiterentwickelt, es gibt keine neuen Versionen und keine Sicherheitsupdates. Der Code bleibt offen, Forks sind willkommen.

Ein Dashboard fürs Homelab, im Look der UwUSuite: Apps mit Live-Status, Widgets für Immich,
Uptime Kuma, Docker, Proxmox, Fehler aus Loki und Host-Werte aus Prometheus, Uhr, Wetter und RSS. Zwei Looks (UwU und Glass mit
Hintergrundbild), ⌘K-Suche, Bearbeiten per Drag & Drop, Anmeldung mit Passkey. Ersetzt Homarr und
übernimmt dessen Board per Import.

Ein Rust-Server (axum, SQLite) mit eingebetteter React-App, als ein Container.

## Installieren

```bash
docker build -f docker/Dockerfile -t ghcr.io/minifyx/uwudash:latest .   # es gibt kein öffentliches Image
cp .env.example .env    # UWUDASH_ORIGIN setzen
docker compose up -d
docker compose logs uwudash | grep "setup code"
```

Mit dem Einrichtungscode aus dem Log ein Passwort setzen,
danach unter Einstellungen → Sicherheit einen Passkey hinzufügen.

Andere Programme lesen den Status der Apps mit einem API-Token aus Einstellungen →
Sicherheit: `curl -H "Authorization: Bearer uwudash_…" https://dash.example.com/api/services`.
Der Token darf nur das, gilt auch nach einem Passwortwechsel weiter und wird dort widerrufen.

Rechnerspezifisches (feste Adresse, Netzwerke, Homarrs Datenbank für den Import) gehört in eine
`compose.override.yaml`, z. B.:

```yaml
services:
  uwudash:
    environment:
      UWUDASH_HOMARR_DB: /homarr/db.sqlite
    volumes:
      - /opt/homarr/appdata/db:/homarr:ro
```

## Integrationen

Unter Einstellungen → Integrationen, Zugangsdaten werden verschlüsselt gespeichert:

| Integration | Adresse | Zugang |
| --- | --- | --- |
| Proxmox | `https://pve.example.com:8006` | API-Token mit der Rolle `PVEAuditor`, als `user@realm!tokenid=secret` |
| Immich | `https://photos.example.com` | API-Key mit der Berechtigung `server.statistics` |
| Uptime Kuma | `https://status.example.com` | API-Key (Einstellungen → API-Keys) |
| Docker | `http://uwudash-docker-proxy:2375` | keiner: der Socket-Proxy aus `compose.yaml` |
| Loki | `http://loki.example.com:3100` | keiner; zählt `error` und `critical` je Dienst |
| Prometheus | `http://prometheus.example.com:9090` | keiner; liest node_exporter (Job `node`) |

## Entwickeln

```bash
cd web && pnpm install && pnpm build && cd ..
cargo run -- --data data --origin http://localhost:8080
```

Die CI läuft lokal:

- `scripts/ci.sh` prüft alles: Web-App (lint, test, build), Rust (fmt, clippy,
  test) und die Shell-Skripte. Mit `scripts/ci.sh image` baut es zusätzlich das Image.
- `scripts/install-hooks.sh` lässt `scripts/ci.sh` vor jedem `git push` laufen
  (`git push --no-verify` überspringt es).

## Lizenz

AGPL-3.0-only
