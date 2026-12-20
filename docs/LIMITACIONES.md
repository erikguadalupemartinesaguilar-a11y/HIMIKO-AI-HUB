# Estado y limitaciones

Verificación anterior (otro entorno, ver `INFORME_FINAL.md` para la auditoría más reciente, que NO pudo compilar): `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings` y
`cargo test --workspace` sin errores; `tsc --noEmit` y `next build` (exportación estática) sin errores;
`cargo check`/`clippy` de `src-tauri` en Linux; `cargo check`/`clippy -p security --target aarch64-linux-android`.

## Probado de verdad
- Todo el núcleo Rust (pruebas automáticas) y el servidor Axum arrancado de forma real (`/api/health`, `/api/stats`, `/api/providers`, crear proyecto).
- Git remoto sin binario externo (libgit2): clone/push/pull sobre transporte local y **clon HTTPS real desde GitHub** (`cargo test -p git-engine -- --include-ignored`).
- API local protegida: token por arranque (`x-himiko-token`) y CORS restringido a la interfaz de la app (pruebas `tests/security.rs`).
- Clave maestra: formato `v2:`, migración desde el formato antiguo en claro, atomicidad y error ante archivo corrupto.

## Escrito pero NO probado (no hay Android SDK/NDK ni dispositivo/emulador en este entorno)
- **Android Keystore (JNI)**: compila y pasa Clippy para `aarch64-linux-android`, pero nunca se ha ejecutado en un teléfono. Si `ndk_context` no estuviera inicializado al abrir el estado, la app devolvería un error en vez de arrancar con la clave sin proteger.
- **Inyección del token** en la WebView (`initialization_script`) y creación de la ventana por código: compila en Linux; sin probar en Android.
- **Compilación de OpenSSL incluido** (`openssl-sys` vendored) con el NDK para libgit2: configurada en el workflow, sin ejecutar.
- **APK**: no existe ningún APK compilado ni instalado. El workflow `android.yml` está sin ejecutar en GitHub; solo se validó con actionlint y simulando sus comprobaciones contra el proyecto que genera `tauri android init` (Gradle 9.9.2, AGP 9.5.2, compileSdk 37). OpenSSL 4.1 incluido + libgit2 se verificó con un clon HTTPS en Linux, no con el NDK.
- Servidor Axum dentro del proceso de Android, tráfico cleartext a 127.0.0.1 (`network_security_config.xml`), rutas de datos en `app_data_dir`.
- Descarga de ZIP exportado: usa un enlace `blob:`; las WebView de Android no siempre gestionan descargas, puede requerir un plugin de guardado de archivos.

## Limitaciones propias de Android
- **Terminal**: sin shell; solo comandos de una lista. `echo`, `pwd`, `ls` y `cat` están implementados dentro de Rust (portables y confinados al proyecto). `git`, `cargo`, `gradle`, `node`, `python3` no existen en Android: la pantalla los marca como no disponibles (se buscan en el PATH, sin ejecutarlos) y Git se hace por la API (libgit2). `cargo`/`gradle`/`node`/`python3` ejecutan código del proyecto por naturaleza: la terminal evita la inyección de shell pero no es un sandbox del sistema operativo.
- **APK Builder**: no se puede ejecutar Gradle/NDK en el teléfono. La alternativa real es generar el workflow de GitHub Actions y compilar en la nube.
- Android 10+ restringe ejecutar binarios descargados y el acceso a almacenamiento externo: los proyectos viven en el almacenamiento privado de la app.

## Aún NO implementado
- Lectores de PDF/DOCX, OCR y búsqueda semántica con embeddings.
- Resaltado de sintaxis en el editor (editor de texto simple).
- Cambio automático de clave tras 429 en streaming.
- Pruebas contra proveedores de IA reales (OpenAI, Anthropic, Gemini…) y GitHub OAuth/PR/Actions: sin credenciales; probado solo con un proveedor local simulado.

## Renovación de la interfaz (chat y voz)

- **Dictado por voz (micrófono): no garantizado en Android.** La interfaz usa la API web `SpeechRecognition`; el WebView de Android normalmente **no** la incluye. La aplicación lo detecta y lo explica en español (botón del micrófono atenuado, modo «Conversación por voz» bloqueado con un aviso). Alternativa que sí funciona: el micrófono del teclado de Android. Para un dictado nativo fiable hace falta un puente Kotlin con `SpeechRecognizer` (pendiente; no se puede validar sin compilar la app).
- **Lectura en voz alta** usa `speechSynthesis` del WebView (motor de síntesis de Android). Depende de que el dispositivo tenga voces en español instaladas.
- **Adjuntos:** solo documentos de texto y código (máx. 200 KB). Imágenes, PDF y Office **no** se procesan: el núcleo solo envía texto a los modelos.
- **Editar mensajes** requiere el campo `edit_from` del núcleo Rust (añadido, sin compilar todavía).
- Ninguna parte de esta renovación se ha ejecutado en un dispositivo.
