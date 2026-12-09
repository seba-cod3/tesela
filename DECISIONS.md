# Decisiones

Registro de decisiones tomadas sin poder consultar, y dudas abiertas. Cada una
indica cómo revertirla si no te convence.

## D1. Nombre "Tesela", sin marca de Magnet
El repo se llama `magnet-rust`, pero la app, el bundle id (`com.tesela.app`) y
el icono son propios para no usar la marca registrada de un producto comercial.
**Revertir**: cambiar `CFBundleName`/`CFBundleIdentifier` en `packaging/Info.plist`.

## D2. Atajos: `⌃⌥` (Control + Option), no `⌘⌥`
La investigación confirma que Magnet usa Control + Option para todo y agrega
Command solo para cambiar de pantalla. Se copió esa convención.

## D3. Dos tercios con `E` (no `R`)
Una fuente (The Sweet Setup, 2022) lista `⌃⌥R` para "dos tercios izquierda";
la convención más extendida (y la de Rectangle) es `⌃⌥E`, que además queda
encima de `D` igual que `T` queda encima de `G`. Se eligió `E`.
**Revertir**: `columns_left = "ctrl+alt+r"` en `[shortcuts]`.

## D4. Modo cuartos = 4 columnas verticales
"Tercios o cuartos según configuración" se interpretó como el mismo gesto
(`D F G` + `E T`) pero con 4 columnas: `D F G H` = cada cuarto, `E/T` = tres
cuartos. Los cuartos "de esquina" (`U I J K`) existen siempre, en ambos modos.
`columns` acepta solo 3 o 4.
**Duda abierta**: si preferís que en modo 4 `E/T` sean mitades, es un cambio de
una línea en `Action::layout`.

## D5. Bordes compartidos entre monitores no ajustan por defecto
Si dos monitores están lado a lado, el borde común no dispara snap (si no, sería
imposible arrastrar una ventana al otro monitor). `drag.snap_on_shared_edges = true`
lo habilita.

## D6. Borde inferior = tercios/cuartos según la posición del cursor
Magnet usa el borde inferior para tercios. Acá el borde inferior se divide en
`columns` segmentos. No hay zona de arrastre para "dos tercios" (solo atajo).

## D7. Restaurar = tamaño previo al *primer* ajuste
Varios ajustes seguidos no pisan el original. Si movés la ventana a mano y la
volvés a ajustar, el "original" pasa a ser esa posición manual. Historial
acotado a 512 ventanas.

## D8. Identidad de ventana por `CFHash` del `AXUIElement`
Se evitó la API privada `_AXUIElementGetWindow`. `CFHash` es consistente con
`CFEqual` para elementos AX. Riesgo bajo: una colisión solo afectaría "restaurar".

## D9. Detección del arrastre sin parchear eventos
El event tap es *listen-only* (no puede bloquear ni modificar clics). La ventana
arrastrada es la que estaba bajo el cursor al hacer clic (`AXUIElementCopyElementAtPosition`).
Se considera "mover" si cambia el origen sin cambiar el tamaño; si cambia el
tamaño es un redimensionado y se ignora; si en 12 eventos no se movió nada
(selección de texto, dibujo) se deja de consultar AX.

## D10. Apps que limitan su tamaño
Tras mover se lee el frame real; si la app no aceptó el tamaño, se reubica la
ventana pegada al borde que tocaba el destino (p. ej. mitad derecha → borde
derecho) y dentro del área visible. Se aplica tamaño → posición → tamaño, y se
desactiva temporalmente `AXEnhancedUserInterface` (Chrome/Electron) mientras se mueve.

## D11. Firma ad-hoc por defecto
No requiere cuenta de Apple Developer. Contra: hay que re-otorgar Accesibilidad
tras cada recompilación (documentado en el README, con la alternativa de un
certificado autofirmado y `SIGN_IDENTITY`).

## D12. Sin dependencias de GUI pesadas
AppKit vía `objc2`, atajos con `global-hotkey` (Carbon, no necesita permiso),
barra de menú con `tray-icon`. Accessibility y CGEventTap con FFI propia mínima
(`crates/tesela/src/macos/ffi.rs`).

## D13. Configuración en `~/.config/tesela/config.toml`
Más fácil de encontrar/versionar que `~/Library/Application Support`.
`TESELA_CONFIG` permite otra ruta.

## D14. Sin verificación en una Mac real todavía
El entorno de desarrollo fue Linux: la parte macOS se verificó con
`cargo check/clippy --target aarch64-apple-darwin` (compila y tipa contra las
APIs reales) y la CI de macOS. El comportamiento en pantalla necesita la prueba
manual del README.
