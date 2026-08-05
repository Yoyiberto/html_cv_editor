# HTML CV Editor (Tauri + Rust)

Editor de escritorio para proyectos HTML/CSS. Sustituye el servidor Python y conserva el flujo original: abrir carpeta o HTML, seleccionar archivos, preview, inspeccionar elementos, editar texto, editar propiedades CSS, guardar con `Ctrl+S`, recargar y limpiar `data-edit-id`.

## Desarrollo

Instala el CLI si no está disponible: `cargo install tauri-cli --version '^2'`.

Desde esta carpeta:

```powershell
cargo tauri dev
```

## Build

```powershell
cargo tauri build
```

El binario directo queda en `target/release/html-cv-editor.exe`. El instalador generado por `cargo tauri build` queda en `target/release/bundle`.
