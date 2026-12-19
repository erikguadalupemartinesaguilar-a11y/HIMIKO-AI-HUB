#!/usr/bin/env python3
"""Permite HTTP en claro SOLO hacia 127.0.0.1/localhost (núcleo Rust embebido) en el proyecto Android
generado por `tauri android init`. Es idempotente y falla con un mensaje claro si la plantilla cambia."""
import pathlib
import re
import sys

root = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "src-tauri/gen/android/app/src/main")
manifest = root / "AndroidManifest.xml"
if not manifest.is_file():
    sys.exit(f"::error::No existe {manifest}: ¿falló `tauri android init`?")

xml_dir = root / "res" / "xml"
xml_dir.mkdir(parents=True, exist_ok=True)
(xml_dir / "network_security_config.xml").write_text(
    """<?xml version="1.0" encoding="utf-8"?>
<network-security-config>
  <domain-config cleartextTrafficPermitted="true">
    <domain includeSubdomains="false">127.0.0.1</domain>
    <domain includeSubdomains="false">localhost</domain>
  </domain-config>
</network-security-config>
""",
    encoding="utf-8",
)

text = manifest.read_text(encoding="utf-8")
if "networkSecurityConfig" not in text:
    text, n = re.subn(
        r"<application\b",
        '<application android:networkSecurityConfig="@xml/network_security_config"',
        text,
        count=1,
    )
    if n != 1:
        sys.exit("::error::No se encontró <application> en AndroidManifest.xml (la plantilla de Tauri cambió).")
# El atributo global habilitaría HTTP en claro hacia cualquier host: se elimina.
text = re.sub(r'\s*android:usesCleartextTraffic="[^"]*"', "", text)
manifest.write_text(text, encoding="utf-8")

final = manifest.read_text(encoding="utf-8")
assert "networkSecurityConfig" in final and "usesCleartextTraffic" not in final
assert "android.permission.INTERNET" in final, "falta el permiso INTERNET"
print("Manifiesto parcheado correctamente:")
print(re.search(r"<application[^>]*>", final, re.S).group(0))
