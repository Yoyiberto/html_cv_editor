# HTML CV Editor (Tauri + Rust)

Editor de escritorio para proyectos HTML/CSS. Sustituye el servidor Python y conserva el flujo original: abrir carpeta o HTML, seleccionar archivos, preview, inspeccionar elementos, editar texto, editar propiedades CSS, guardar con `Ctrl+S`, recargar y limpiar `data-edit-id`.

## Desarrollo

Instala el CLI si no está disponible: `cargo install tauri-cli --version '^2'`.

Desde esta carpeta, para usar la aplicación sin ningún servidor local:

```powershell
cargo build --release
C:\rust-target\tauri\release\html-cv-editor.exe
```

`cargo tauri dev` requiere un servidor frontend en `http://localhost:1420`; el ejecutable de producción no tiene esa dependencia porque incluye el frontend dentro del binario.

## Build

```powershell
cargo tauri build
```

El binario directo queda en `C:/rust-target/tauri/release/html-cv-editor.exe` (target compartido con los otros proyectos Tauri, ver `.cargo/config.toml`). El instalador generado por `cargo tauri build` queda en `C:/rust-target/tauri/release/bundle`.
