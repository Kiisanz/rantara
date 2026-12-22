#!/usr/bin/env bash
# Daily logical backup of the Rantara database with rotation.
# Usage: deploy/backup.sh [keep_days]   (run from the repository root on the server)
set -euo pipefail

keep_days="${1:-14}"
project="${RANTARA_PROJECT:-rantara}"
root="$(cd "$(dirname "$0")/.." && pwd)"
dir="$root/deploy/backups"
mkdir -p "$dir"
chmod 700 "$dir"

file="$dir/rantara-$(date -u +%Y%m%dT%H%M%SZ).dump"
docker compose -p "$project" -f "$root/deploy/compose.yaml" exec -T postgis \
    pg_dump -U rantara -d rantara --format=custom > "$file.partial"
mv "$file.partial" "$file"
chmod 600 "$file"

find "$dir" -name 'rantara-*.dump' -mtime +"$keep_days" -delete
echo "backup: $(du -h "$file" | cut -f1) $file"
