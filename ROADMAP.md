# Roadmap

Contexto persistente entre sesiones. Estado al 2026-11-29.

## Hecho (v0.1)
- Core puro y testeado: geometría, layouts (mitades, cuartos, tercios/cuartos
  verticales, maximizar, centrar), zonas de arrastre multi-monitor, máquina de
  estados del arrastre, parseo de atajos, configuración TOML con validación,
  motor con restaurar y cambio de pantalla, corrección por tamaño mínimo.
- Capa macOS: Accessibility, CGEventTap listen-only, overlay de previsualización,
  atajos globales, menú en la barra, permiso con reintento automático.
- Empaquetado `.app` + firma, CI Linux/macOS, README.

## Próximo (prioridad por impacto / costo)
1. **Validar en una Mac real** con la lista de prueba manual del README y anotar
   lo que falle (sobre todo: detección de arrastre en Chrome/Electron, apps con
   tamaño mínimo, monitores con distinta escala).
2. Ciclo de tamaños al repetir atajo (p. ej. `⌃⌥←` 1/2 → 2/3 → 1/3), opcional por config.
3. Zona de arrastre para dos tercios (borde inferior arrastrando entre segmentos).
4. Modificador para suspender el ajuste mientras se arrastra (p. ej. mantener `⌘`).
5. Lista de apps excluidas (`ignore_apps = ["com.apple.FinalCut"]`).
6. Recarga automática al guardar el archivo de configuración (FSEvents).
7. "Abrir al iniciar sesión" desde el menú (`SMAppService`).
8. Animación/bordes redondeados en la previsualización (QuartzCore).
9. Releases firmadas y notarizadas en GitHub (requiere cuenta de desarrollador).

## Notas técnicas para retomar
- Coordenadas: todo el core usa origen arriba-izquierda (AX/Quartz). AppKit
  (`NSScreen`, `NSWindow`) usa abajo-izquierda: convertir con `Rect::flip_y(alto_pantalla_principal)`.
- Todo corre en el hilo principal; el estado está en un `thread_local` (`macos/mod.rs`).
- Nuevas acciones: agregarlas a `Action` (+ `all()`, `Display`, `label`),
  a `DEFAULT_SHORTCUTS` y a un grupo del menú en `macos/tray.rs`.
