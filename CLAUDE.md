# Mosa Native

## Objetivo

Moodboards con boards anidados, hechos de archivos normales en el disco, en una app nativa
de Rust sin navegador por dentro. Tiene que abrir casi al instante y usar poca memoria.

**Para quién:** cualquiera que quiera usarla o aportar. Es pública y de código abierto.

**Terminado (0.1):**

- Abro una carpeta y veo sus notas en un canvas.
- Me desplazo, hago zoom y muevo notas con el mouse.
- Cierro, abro y todo sigue en su sitio.

**Después:** editar notas con formato, que es lo más difícil y va primero; luego, que lo que
Claude cambia en los archivos aparezca solo y que pueda pedir una captura del board.

## Decisiones

- **Datos:** el mismo formato de carpetas y `board.json` que Mosa. Lo que esta app no
  entienda de un `board.json` se conserva al guardar.
- **Pruebas:** siempre sobre una copia de los boards, nunca sobre los originales.
- **Estructura:** un workspace de Cargo, con cada parte en su carpeta de `crates/`.
- **Licencia:** AGPL-3.0.
- **Idioma:** la interfaz, el README y todo lo de GitHub van en inglés.
- **Nada personal en el repo:** es público. Ni textos, imágenes o nombres de boards del
  usuario, ni rutas de su máquina.
