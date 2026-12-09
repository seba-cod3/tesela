# Tesela

Gestor de ventanas para macOS escrito en Rust. Acomoda la ventana activa en
mitades, cuartos, tercios (o cuartos verticales) con atajos de teclado, o
arrastrándola a los bordes de la pantalla. Es una alternativa libre a apps como
Magnet: replica la funcionalidad, no el nombre ni los recursos.

- Atajos globales configurables (por defecto `⌃ Control + ⌥ Option`).
- Arrastre a los bordes con previsualización semitransparente.
- Modo **tercios** o **cuartos** (`columns = 3 | 4`).
- Multi-monitor: mover a la pantalla siguiente/anterior y zonas de arrastre por pantalla.
- Restaurar la ventana al tamaño que tenía antes del primer ajuste.
- Separación opcional entre ventanas (`gap`).
- Icono en la barra de menú, sin icono en el Dock.

## Atajos por defecto

| Acción | Atajo |
|---|---|
| Mitad izquierda / derecha | `⌃⌥ ←` / `⌃⌥ →` |
| Mitad superior / inferior | `⌃⌥ ↑` / `⌃⌥ ↓` |
| Cuartos: sup. izq. / sup. der. / inf. izq. / inf. der. | `⌃⌥ U` / `⌃⌥ I` / `⌃⌥ J` / `⌃⌥ K` |
| 1º / 2º / 3º tercio | `⌃⌥ D` / `⌃⌥ F` / `⌃⌥ G` |
| 4º cuarto (solo con `columns = 4`) | `⌃⌥ H` |
| Dos tercios izquierda / derecha (tres cuartos con `columns = 4`) | `⌃⌥ E` / `⌃⌥ T` |
| Maximizar | `⌃⌥ ↩` |
| Centrar | `⌃⌥ C` |
| Restaurar | `⌃⌥ ⌫` (delete) |
| Pantalla siguiente / anterior | `⌃⌥⌘ →` / `⌃⌥⌘ ←` |

Con `columns = 4`, `D F G H` son los cuatro cuartos verticales de izquierda a derecha.

### Zonas de arrastre

| Llevar el cursor a… | Resultado |
|---|---|
| Borde izquierdo / derecho | Mitad izquierda / derecha |
| Borde superior | Maximizar |
| Una esquina | El cuarto de esa esquina |
| Borde inferior | El tercio (o cuarto) que está debajo del cursor |

Los bordes que una pantalla comparte con otra no disparan el ajuste (así podés
pasar ventanas de un monitor a otro). Se puede cambiar con `drag.snap_on_shared_edges`.

## Requisitos

- macOS 11 o superior (Apple Silicon o Intel).
- Rust estable: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`
- Xcode Command Line Tools (para `codesign` y el linker): `xcode-select --install`

## Instalación

```bash
git clone https://github.com/seba-cod3/magnet-rust.git
cd magnet-rust
./scripts/bundle-macos.sh            # compila en release, arma dist/Tesela.app y la firma
INSTALL=1 ./scripts/bundle-macos.sh  # lo mismo y además la copia a /Applications
open /Applications/Tesela.app        # o: open dist/Tesela.app
```

Opciones del script:

| Variable | Efecto |
|---|---|
| `INSTALL=1` | Copia la app a `/Applications` (cierra la instancia anterior) |
| `UNIVERSAL=1` | Binario universal arm64 + x86_64 |
| `SIGN_IDENTITY="Nombre"` | Firma con un certificado en vez de ad-hoc (ver abajo) |

### Por qué hay que empaquetar y firmar

macOS guarda el permiso de Accesibilidad asociado a la **firma** del ejecutable.
Un binario suelto de `target/release` funciona, pero el permiso queda asignado a
la Terminal que lo lanzó y se pierde fácil. Por eso el script arma un `.app` con
identificador fijo (`com.tesela.app`) y lo firma.

## Permiso de Accesibilidad

Tesela necesita Accesibilidad para mover ventanas de otras apps y para detectar
el arrastre.

1. Abrí Tesela. macOS muestra un aviso: tocá **Abrir Configuración del Sistema**.
   También podés ir al menú de Tesela → **Dar permiso de Accesibilidad…**
2. En **Configuración del Sistema → Privacidad y seguridad → Accesibilidad**,
   activá **Tesela**.
3. No hace falta reiniciar: Tesela lo detecta en unos segundos.

### Después de recompilar

Con la firma ad-hoc, cada compilación genera una firma distinta y macOS deja de
reconocer el permiso (aparece activado pero no funciona). Solución:

```bash
tccutil reset Accessibility com.tesela.app
open /Applications/Tesela.app   # y volver a otorgar el permiso
```

Para evitarlo, creá un certificado propio una sola vez: **Acceso a Llaveros →
Asistente para certificados → Crear un certificado…**, nombre `Tesela Dev`, tipo
**Firma de código**. Después compilá con:

```bash
SIGN_IDENTITY="Tesela Dev" INSTALL=1 ./scripts/bundle-macos.sh
```

### Conflicto con el mosaico nativo de macOS 15+

macOS Sequoia trae su propio ajuste al arrastrar a los bordes. Si ves dos
previsualizaciones, desactivá el nativo en **Configuración del Sistema →
Escritorio y Dock → Ventanas → "Arrastrar ventanas a los bordes de la pantalla
para organizarlas en mosaico"**.

## Iniciar al encender la Mac

**Configuración del Sistema → General → Ítems de inicio → Abrir al iniciar
sesión → +** y elegí `Tesela.app`.

## Configuración

El archivo es `~/.config/tesela/config.toml` (se crea con los valores por
defecto la primera vez). Otra ruta: variable `TESELA_CONFIG`. Después de editar,
usá **Recargar configuración** en el menú. Los cambios del menú (columnas,
arrastre) se guardan en el mismo archivo sin borrar tus comentarios.

```toml
# 3 = tercios, 4 = cuartos
columns = 3
# Separación en puntos entre ventanas y bordes
gap = 0.0

[drag]
enabled = true
edge_threshold = 5.0        # qué tan cerca del borde tiene que estar el cursor
corner_size = 40.0          # largo de las zonas de esquina
snap_on_shared_edges = false

[shortcuts]
# Modificadores: ctrl, alt (option), shift, cmd. "none" desactiva un atajo.
column_1 = "ctrl+alt+d"
center = "none"
```

Acciones disponibles: `left_half`, `right_half`, `top_half`, `bottom_half`,
`top_left`, `top_right`, `bottom_left`, `bottom_right`, `column_1` … `column_4`,
`columns_left`, `columns_right`, `maximize`, `center`, `restore`, `next_display`,
`previous_display`.

Teclas: letras, dígitos, `left right up down`, `return`, `backspace` (delete),
`forwarddelete`, `space`, `tab`, `escape`, `home`, `end`, `pageup`, `pagedown`,
`f1` … `f20` y los signos `-` `=` `[` `]` `;` `'` `,` `.` `/` `\` y `` ` ``.

Comandos útiles:

```bash
tesela --print-config        # configuración por defecto completa
tesela --check-config        # valida tu archivo (o: --check-config ruta.toml)
tesela --config-path
```

(El ejecutable está en `/Applications/Tesela.app/Contents/MacOS/tesela`.)

## Tests

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

Toda la lógica (geometría, layouts, zonas de arrastre, detección de arrastre vs.
redimensionado, atajos, configuración, restaurar, cambio de pantalla, apps que
limitan su tamaño) vive en `crates/tesela-core`, no depende de macOS y se testea
en cualquier sistema con un `WindowSystem` falso (`tesela_core::mock`). La capa
macOS (`crates/tesela/src/macos`) es una traducción fina a las APIs del sistema;
en macOS, `cargo test` también corre sus tests de mapeo de teclas.

Compilar la parte macOS desde Linux, sin linkear: `rustup target add
aarch64-apple-darwin && cargo check --target aarch64-apple-darwin --workspace`.

La CI (GitHub Actions) corre formato, clippy y tests en Linux, y clippy, tests y
el empaquetado del `.app` en macOS.

### Prueba manual en macOS

1. `INSTALL=1 ./scripts/bundle-macos.sh && open /Applications/Tesela.app`, otorgá el permiso.
2. Aparece el icono (marco con tres columnas) en la barra de menú.
3. Con una ventana de Safari/Finder activa, probá `⌃⌥←`, `⌃⌥→`, `⌃⌥D`, `⌃⌥F`, `⌃⌥G`,
   `⌃⌥E`, `⌃⌥T`, `⌃⌥U`, `⌃⌥↩`, `⌃⌥C`. Después de varios, `⌃⌥⌫` vuelve al tamaño original.
4. Arrastrá una ventana por la barra de título al borde izquierdo: aparece la
   previsualización azul; al soltar ocupa la mitad. Probá esquinas, borde
   superior y borde inferior (izquierda/centro/derecha).
5. Arrastrá desde el borde de una ventana (redimensionar) hasta el borde de la
   pantalla: **no** debe ajustarse.
6. Menú → Columnas → Cuartos (4). `⌃⌥H` ahora funciona y `⌃⌥E` deja tres cuartos.
7. Con dos monitores: `⌃⌥⌘→` mueve la ventana manteniendo su layout; arrastrar
   una ventana de un monitor al otro no la ajusta en el borde compartido.
8. Apps con tamaño mínimo (p. ej. Configuración del Sistema) en `⌃⌥→`: deben quedar
   pegadas al borde derecho, no salirse de la pantalla.
9. Terminal: `log stream --predicate 'process == "tesela"'` o lanzá
   `/Applications/Tesela.app/Contents/MacOS/tesela` desde una terminal para ver los logs.

## Estructura

```
crates/tesela-core/   lógica pura y tests
crates/tesela/        binario: CLI + capa macOS (AX, CGEventTap, atajos, menú, overlay)
packaging/Info.plist  metadatos del .app (LSUIElement = sin Dock)
scripts/bundle-macos.sh
docs/PLAN.md          investigación y plan
DECISIONS.md          decisiones tomadas y dudas abiertas
ROADMAP.md            próximos pasos
```

## Licencia

MIT
