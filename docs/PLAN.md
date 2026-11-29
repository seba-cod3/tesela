# Plan: Tesela, gestor de ventanas por snapping para macOS en Rust

## 1. Investigación: qué hace Magnet

Magnet es una app paga de macOS que acomoda ventanas en regiones de la pantalla
(mitades, cuartos, tercios) con atajos de teclado o arrastrando la ventana a los
bordes. Tesela replica la **funcionalidad**, no el nombre, la marca ni los assets.

### Atajos por defecto de Magnet (verificados)

Todos usan `⌃ Control + ⌥ Option`:

| Acción | Atajo |
|---|---|
| Mitad izquierda / derecha | `⌃⌥ ←` / `⌃⌥ →` |
| Mitad superior / inferior | `⌃⌥ ↑` / `⌃⌥ ↓` |
| Cuarto sup. izq. / sup. der. / inf. izq. / inf. der. | `⌃⌥ U` / `⌃⌥ I` / `⌃⌥ J` / `⌃⌥ K` |
| Tercio izquierdo / central / derecho | `⌃⌥ D` / `⌃⌥ F` / `⌃⌥ G` |
| Dos tercios izquierda / derecha | `⌃⌥ E` / `⌃⌥ T` |
| Maximizar | `⌃⌥ ↩ Return` |
| Centrar | `⌃⌥ C` |
| Restaurar tamaño previo | `⌃⌥ ⌫ Delete` |
| Pantalla siguiente / anterior | `⌃⌥⌘ →` / `⌃⌥⌘ ←` |

Lo que recordabas ("Command y Option ... D, F, G") es casi correcto: el modificador
es **Control + Option**, no Command. Command solo entra en mover entre pantallas.

Fuente principal: [The Sweet Setup, "Magnet snaps windows to where you need them"](https://thesweetsetup.com/magnet-snaps-windows-to-where-you-need-them/).
Esa fuente lista `R` para dos tercios a la izquierda; se usa `E` (ver `DECISIONS.md`).

### Arrastre a los bordes (drag to snap)

- Borde izquierdo / derecho: mitad izquierda / derecha.
- Borde superior: maximizar.
- Esquinas: el cuarto de esa esquina.
- Borde inferior: tercios según la posición horizontal del cursor.
- Mientras se arrastra se muestra una previsualización semitransparente del destino.

## 2. Alcance de Tesela v0.1

1. Atajos globales para todas las acciones de la tabla (configurables).
2. Modo de columnas configurable: `columns = 3` (tercios, como Magnet) o
   `columns = 4` (cuartos verticales). `D F G (H)` son columna 1..N y `E / T` son
   las N-1 columnas de la izquierda / derecha.
3. Drag-to-edge con overlay de previsualización.
4. Multi-monitor: pantalla siguiente/anterior y zonas de arrastre por pantalla.
   Los bordes compartidos entre dos monitores no disparan snap por defecto.
5. Icono en la barra de menú: activar/desactivar arrastre, abrir y recargar la
   configuración, permiso de Accesibilidad, salir.
6. Pedido y verificación del permiso de Accesibilidad.
7. Restaurar el tamaño previo al primer snap.
8. Separación opcional (`gap`) entre ventanas.

## 3. Arquitectura

```
crates/
  tesela-core/   lógica pura, sin dependencias del SO, 100% testeable en Linux
    geometry     Rect/Point, conversión de coordenadas Cocoa <-> top-left
    layout       Layout -> frame destino (redondeo sin huecos, gap)
    snap         cursor + pantallas -> zona de snap
    drag         máquina de estados del arrastre (detecta mover vs redimensionar)
    hotkey       parseo "ctrl+alt+d" <-> Hotkey
    config       TOML con defaults, validación, merge de atajos
    engine       acciones, historial para restaurar, cambio de pantalla,
                 corrección cuando la app limita el tamaño (lee el frame real)
    mock         WindowSystem falso para tests
  tesela/        binario macOS
    ax           Accessibility API (AXUIElement) -> impl WindowSystem
    screens      NSScreen -> Screen
    event_tap    CGEventTap (mouse down/drag/up), listen-only
    hotkeys      global-hotkey (Carbon)
    overlay      NSWindow sin borde, transparente, ignora el mouse
    tray         tray-icon + muda (barra de menú)
```

El SO queda detrás del trait `WindowSystem`, así el motor y la máquina de arrastre
se prueban con un mock. La capa macOS es fina: traduce llamadas y eventos.

## 4. Riesgos conocidos

- **Permiso de Accesibilidad atado a la firma del binario**: se empaqueta como
  `.app` y se firma ad-hoc. Cada rebuild cambia la firma, hay que volver a otorgar
  el permiso (documentado en el README).
- **Apps que limitan su tamaño** (mínimos, Terminal en celdas): después de mover se
  lee el frame real y se reubica para quedar anclado al borde correcto.
- **Coordenadas**: AX usa origen arriba-izquierda; AppKit abajo-izquierda. La
  conversión está en `geometry` y tiene tests.
- **Sin macOS en el entorno de desarrollo**: se compila con `cargo check --target
  aarch64-apple-darwin` y CI en GitHub Actions corre en `macos-latest`. La prueba
  funcional es manual (pasos en el README).

## 5. Entregables

`README.md` (clonar, compilar, empaquetar, firmar, permisos, usar, configurar,
testear), `DECISIONS.md`, `ROADMAP.md`, tests unitarios del core, CI.
