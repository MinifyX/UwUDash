# Changelog

## Unveröffentlicht

- API-Tokens nur zum Lesen des Dienst-Status: unter Einstellungen → Sicherheit erstellen und
  widerrufen, gespeichert nur als Hash, gesendet als `Authorization: Bearer …` an
  `GET /api/services` (Name, läuft/läuft nicht, Zeitpunkt). Für andere Routen gelten sie nicht.

## 0.1.0

Die erste Version: ein eigenes Dashboard statt Homarr.

- Kacheln für Apps mit Live-Status und Antwortzeit, in Gruppen, mit Bildern aus dashboard-icons,
  per Adresse oder hochgeladen
- Widgets: Uhr, Wetter (Open-Meteo), RSS/Atom, Notiz, Immich, Uptime Kuma, Docker, Proxmox
- Bearbeiten-Modus mit Drag & Drop, Größen bis 12 × 12 Felder
- Suche mit ⌘K oder „/“, sonst Websuche
- Zwei Looks: UwU und Glass mit Hintergrundbild (eigene Bilder möglich), hell/dunkel, Kontrast,
  weniger Bewegung
- Anmeldung mit Passkey, Passwort als Rückfall; Einrichtungscode beim ersten Start
- Zugangsdaten der Integrationen verschlüsselt gespeichert (AES-256-GCM)
- Import aus Homarr: Apps, Gruppen und Widgets aus dessen Datenbank
